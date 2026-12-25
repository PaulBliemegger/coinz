use super::{Definition, Rule, snapshot, validate};
use crate::{
    AppState, auth, classification,
    error::{AppError, Result},
    transfers::{self, Eligibility, Impact},
};
use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::{FromRow, SqliteConnection};
use tower_sessions::Session;

#[derive(Clone, Serialize, FromRow)]
pub struct Example {
    pub(super) id: String,
    date: String,
    pub(super) description: String,
    amount_cents: String,
    revision: i64,
}
#[derive(FromRow)]
pub(super) struct RecordedEntry {
    #[sqlx(flatten)]
    pub(super) example: Example,
    pub(super) source_id: Option<String>,
    pub(super) category_id: Option<String>,
    pub(super) category_archived: bool,
}

pub(super) async fn recorded_entries(
    conn: &mut SqliteConnection,
    owner: &str,
    source_id: Option<&str>,
    include_refunds: bool,
) -> Result<Vec<RecordedEntry>> {
    Ok(sqlx::query_as(
        "SELECT t.id,t.date,t.description,CAST(t.amount_cents AS TEXT) AS amount_cents,t.revision,
                t.source_id,c.category_id,COALESCE(category.archived,0) AS category_archived
         FROM ledger_activity t
         LEFT JOIN entry_categories c ON c.transaction_id=t.id AND c.user_id=t.user_id
         LEFT JOIN classifications category ON category.id=c.category_id AND category.user_id=t.user_id
         WHERE t.user_id=?1 AND (?3 OR t.purchase_id IS NULL) AND (?2 IS NULL OR t.source_id=?2)
         ORDER BY t.date DESC,t.id",
    )
    .bind(owner)
    .bind(source_id)
    .bind(include_refunds)
    .fetch_all(conn)
    .await?)
}
#[derive(Serialize)]
pub struct Preview {
    match_count: usize,
    examples: Vec<Example>,
    uncategorized_count: usize,
    uncategorized_examples: Vec<Example>,
}
pub async fn preview_definition(
    State(state): State<AppState>,
    session: Session,
    Json(input): Json<Definition>,
) -> Result<Json<Preview>> {
    let user = auth::user(&session, &state.pool).await?;
    let mut tx = state.pool.begin().await?;
    let (_, pattern) = validate(&mut tx, &user.id, &input).await?;
    let entries = recorded_entries(
        &mut tx,
        &user.id,
        input.source_id.as_deref(),
        input.mark_transfer,
    )
    .await?;
    let matches: Vec<_> = entries
        .iter()
        .filter(|entry| input.operator.matches(&pattern, &entry.example.description))
        .collect();
    let uncategorized: Vec<_> = matches
        .iter()
        .filter(|entry| entry.category_id.is_none())
        .collect();
    let result = Preview {
        match_count: matches.len(),
        examples: matches
            .iter()
            .take(10)
            .map(|row| row.example.clone())
            .collect(),
        uncategorized_count: uncategorized.len(),
        uncategorized_examples: uncategorized
            .iter()
            .take(10)
            .map(|row| row.example.clone())
            .collect(),
    };
    tx.commit().await?;
    Ok(Json(result))
}
#[derive(Serialize)]
pub struct Change {
    mark_transfer: bool,
    entry: Example,
    category_id: Option<String>,
    label_ids: Vec<String>,
}
#[derive(Serialize)]
pub struct ApplyPreview {
    transfers: Impact,
    affected_entries: usize,
    token: String,
    examples: Vec<Change>,
}
#[derive(Default, Serialize)]
struct Review {
    transfers: Impact,
    changes: Vec<Change>,
    // Bind blocked and already-correct matches to the same preview as eligible entries.
    matches: Vec<(String, i64)>,
}

async fn changes(conn: &mut SqliteConnection, owner: &str, rule: &Rule) -> Result<Review> {
    if !rule.enabled {
        return Err(AppError::invalid(
            "Enable this rule before applying it to history.",
        ));
    }
    let mut result = Review::default();
    let entries =
        recorded_entries(conn, owner, rule.source_id.as_deref(), rule.mark_transfer).await?;
    for recorded in entries {
        let entry = recorded.example;
        if !rule.matches(&entry.description, recorded.source_id.as_deref()) {
            continue;
        }
        let mark_transfer = if rule.mark_transfer {
            result.matches.push((entry.id.clone(), entry.revision));
            match result
                .transfers
                .assess(conn, owner, &entry.id, true)
                .await?
            {
                Eligibility::Blocked => continue,
                Eligibility::AlreadyCorrect => false,
                Eligibility::Change => true,
            }
        } else {
            false
        };
        let labels = if rule.label_ids.is_empty() {
            Vec::new()
        } else {
            classification::entry_labels(conn, owner, &entry.id).await?
        };
        let category_id = if recorded.category_id.is_none() {
            rule.category_id.clone()
        } else {
            None
        };
        let label_ids: Vec<_> = rule
            .label_ids
            .iter()
            .filter(|id| !labels.iter().any(|l| &l.id == *id))
            .cloned()
            .collect();
        if mark_transfer || category_id.is_some() || !label_ids.is_empty() {
            result.changes.push(Change {
                mark_transfer,
                entry,
                category_id,
                label_ids,
            });
        }
    }
    Ok(result)
}
async fn review(conn: &mut SqliteConnection, owner: &str, id: &str) -> Result<(String, Review)> {
    let snapshot = snapshot(conn, owner).await?;
    let rule = snapshot
        .rules
        .iter()
        .find(|r| r.id == id)
        .ok_or_else(AppError::not_found)?;
    let changes = changes(conn, owner, rule).await?;
    let bytes = serde_json::to_vec(&(
        owner,
        snapshot.revision,
        rule.id.as_str(),
        rule.revision,
        &changes,
    ))
    .map_err(AppError::internal)?;
    Ok((format!("{:x}", Sha256::digest(bytes)), changes))
}
pub async fn preview_apply(
    State(state): State<AppState>,
    session: Session,
    Path(id): Path<String>,
) -> Result<Json<ApplyPreview>> {
    let user = auth::user(&session, &state.pool).await?;
    let mut tx = state.pool.begin().await?;
    let (token, changes) = review(&mut tx, &user.id, &id).await?;
    let result = ApplyPreview {
        transfers: changes.transfers,
        affected_entries: changes.changes.len(),
        token,
        examples: changes.changes.into_iter().take(10).collect(),
    };
    tx.commit().await?;
    Ok(Json(result))
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Confirmation {
    pub token: String,
}
pub async fn apply(
    State(state): State<AppState>,
    session: Session,
    Path(id): Path<String>,
    Json(input): Json<Confirmation>,
) -> Result<StatusCode> {
    let user = auth::user(&session, &state.pool).await?;
    let mut tx = state.pool.begin_with("BEGIN IMMEDIATE").await?;
    let (token, changes) = review(&mut tx, &user.id, &id).await?;
    if token != input.token {
        return Err(AppError::invalid(
            "The rule or matching entries changed. Preview history again.",
        ));
    }
    for change in changes.changes {
        if change.mark_transfer {
            transfers::set(&mut tx, &user.id, &change.entry.id, true).await?;
        }
        if let Some(id) = change.category_id {
            classification::set_category(&mut tx, &user.id, &change.entry.id, Some(&id)).await?;
        }
        for id in change.label_ids {
            classification::change_label(&mut tx, &user.id, &change.entry.id, &id, true).await?;
        }
    }
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
