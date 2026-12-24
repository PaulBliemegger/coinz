use super::{Definition, Rule, snapshot, validate};
use crate::{
    AppState, auth, classification,
    error::{AppError, Result},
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
) -> Result<Vec<RecordedEntry>> {
    Ok(sqlx::query_as(
        "SELECT t.id,t.date,t.description,CAST(t.amount_cents AS TEXT) AS amount_cents,t.revision,
                t.source_id,c.category_id,COALESCE(category.archived,0) AS category_archived
         FROM ledger_activity t
         LEFT JOIN entry_categories c ON c.transaction_id=t.id AND c.user_id=t.user_id
         LEFT JOIN classifications category ON category.id=c.category_id AND category.user_id=t.user_id
         WHERE t.user_id=?1 AND t.purchase_id IS NULL AND (?2 IS NULL OR t.source_id=?2)
         ORDER BY t.date DESC,t.id",
    )
    .bind(owner)
    .bind(source_id)
    .fetch_all(conn)
    .await?)
}
async fn examples(conn: &mut SqliteConnection, owner: &str) -> Result<Vec<Example>> {
    Ok(sqlx::query_as("SELECT id,date,description,CAST(amount_cents AS TEXT) AS amount_cents,revision FROM ledger_activity WHERE user_id=? AND purchase_id IS NULL ORDER BY date DESC,id").bind(owner).fetch_all(conn).await?)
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
    let entries = recorded_entries(&mut tx, &user.id, input.source_id.as_deref()).await?;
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
    entry: Example,
    category_id: Option<String>,
    label_ids: Vec<String>,
}
#[derive(Serialize)]
pub struct ApplyPreview {
    affected_entries: usize,
    token: String,
    examples: Vec<Change>,
}
async fn changes(conn: &mut SqliteConnection, owner: &str, rule: &Rule) -> Result<Vec<Change>> {
    if !rule.enabled {
        return Err(AppError::invalid(
            "Enable this rule before applying it to history.",
        ));
    }
    let mut result = Vec::new();
    for entry in examples(conn, owner).await? {
        let source: Option<String> =
            sqlx::query_scalar("SELECT source_id FROM transactions WHERE user_id=? AND id=?")
                .bind(owner)
                .bind(&entry.id)
                .fetch_one(&mut *conn)
                .await?;
        if !rule.matches(&entry.description, source.as_deref()) {
            continue;
        }
        let category = classification::entry_category(conn, owner, &entry.id).await?;
        let labels = classification::entry_labels(conn, owner, &entry.id).await?;
        let category_id = if category.is_none() {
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
        if category_id.is_some() || !label_ids.is_empty() {
            result.push(Change {
                entry,
                category_id,
                label_ids,
            });
        }
    }
    Ok(result)
}
async fn review(
    conn: &mut SqliteConnection,
    owner: &str,
    id: &str,
) -> Result<(String, Vec<Change>)> {
    let snapshot = snapshot(conn, owner).await?;
    let rule = snapshot
        .rules
        .iter()
        .find(|r| r.id == id)
        .ok_or_else(AppError::not_found)?;
    let changes = changes(conn, owner, rule).await?;
    let bytes = serde_json::to_vec(&(snapshot.revision, rule.id.as_str(), rule.revision, &changes))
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
        affected_entries: changes.len(),
        token,
        examples: changes.into_iter().take(10).collect(),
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
    for change in changes {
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
