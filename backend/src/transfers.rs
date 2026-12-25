use crate::{
    AppState, auth,
    error::{AppError, Result},
    ledger,
};
use axum::{
    Json,
    extract::State,
    http::{HeaderMap, StatusCode},
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::SqliteConnection;
use tower_sessions::Session;

#[derive(Default, Serialize)]
pub(crate) struct Impact {
    affected_entries: usize,
    already_correct: usize,
    blocked: usize,
    #[serde(serialize_with = "cents")]
    income_delta_cents: i128,
    #[serde(serialize_with = "cents")]
    spending_delta_cents: i128,
    #[serde(serialize_with = "cents")]
    net_delta_cents: i128,
}
fn cents<S: serde::Serializer>(value: &i128, s: S) -> std::result::Result<S::Ok, S::Error> {
    s.collect_str(value)
}

#[derive(Serialize, PartialEq)]
pub(crate) enum Eligibility {
    Change,
    AlreadyCorrect,
    Blocked,
}

impl Impact {
    pub(crate) async fn assess(
        &mut self,
        conn: &mut SqliteConnection,
        owner: &str,
        id: &str,
        mark: bool,
    ) -> Result<Eligibility> {
        let (current,amount,linked):(bool,i64,bool)=sqlx::query_as(
        "SELECT is_transfer,amount_cents,
             EXISTS(SELECT 1 FROM refund_links WHERE user_id=?1 AND (transaction_id=?2 OR purchase_id=?2))
             OR EXISTS(SELECT 1 FROM income_receipts WHERE user_id=?1 AND transaction_id=?2)
         FROM transactions WHERE user_id=?1 AND id=?2")
            .bind(owner).bind(id).fetch_optional(conn).await?.ok_or_else(AppError::not_found)?;
        if current == mark {
            self.already_correct += 1;
            return Ok(Eligibility::AlreadyCorrect);
        }
        if linked {
            self.blocked += 1;
            return Ok(Eligibility::Blocked);
        }
        self.affected_entries += 1;
        let delta = if mark {
            -i128::from(amount)
        } else {
            i128::from(amount)
        };
        if amount > 0 {
            self.income_delta_cents += delta;
        } else {
            self.spending_delta_cents -= delta;
        }
        self.net_delta_cents += delta;
        Ok(Eligibility::Change)
    }
}

// Call only after assessment under the same SQLite write lock.
pub(crate) async fn set(
    conn: &mut SqliteConnection,
    owner: &str,
    id: &str,
    mark: bool,
) -> Result<()> {
    sqlx::query("UPDATE transactions SET is_transfer=? WHERE id=? AND user_id=?")
        .bind(mark)
        .bind(id)
        .bind(owner)
        .execute(conn)
        .await?;
    Ok(())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Selection {
    ids: Vec<String>,
    is_transfer: bool,
    token: Option<String>,
}
#[derive(Serialize)]
pub struct Preview {
    token: String,
    #[serde(flatten)]
    impact: Impact,
}

async fn review(
    conn: &mut SqliteConnection,
    owner: &str,
    headers: &HeaderMap,
    input: &Selection,
) -> Result<(Preview, Vec<String>)> {
    let ids = &input.ids;
    if ids.is_empty()
        || ids.len() > 100
        || ids.iter().collect::<std::collections::HashSet<_>>().len() != ids.len()
    {
        return Err(AppError::invalid(
            "Select between 1 and 100 distinct entries.",
        ));
    }
    let revisions = ledger::check_revisions(conn, owner, ids, headers).await?;
    let mut impact = Impact::default();
    let mut changes = Vec::new();
    let mut states = Vec::new();
    for id in ids {
        let state = impact.assess(conn, owner, id, input.is_transfer).await?;
        if state == Eligibility::Change {
            changes.push(id.clone());
        }
        states.push(state);
    }
    let bytes = serde_json::to_vec(&(owner, ids, input.is_transfer, revisions, states, &impact))
        .map_err(AppError::internal)?;
    Ok((
        Preview {
            token: format!("{:x}", Sha256::digest(bytes)),
            impact,
        },
        changes,
    ))
}

pub async fn preview(
    State(state): State<AppState>,
    session: Session,
    headers: HeaderMap,
    Json(input): Json<Selection>,
) -> Result<Json<Preview>> {
    let owner = auth::user(&session, &state.pool).await?.id;
    let mut tx = state.pool.begin().await?;
    let (result, _) = review(&mut tx, &owner, &headers, &input).await?;
    tx.commit().await?;
    Ok(Json(result))
}

pub async fn apply(
    State(state): State<AppState>,
    session: Session,
    headers: HeaderMap,
    Json(input): Json<Selection>,
) -> Result<StatusCode> {
    let owner = auth::user(&session, &state.pool).await?.id;
    let mut tx = state.pool.begin_with("BEGIN IMMEDIATE").await?;
    let (preview, changes) = review(&mut tx, &owner, &headers, &input).await?;
    if input.token.as_ref() != Some(&preview.token) {
        return Err(AppError::invalid(
            "The selection changed. Review transfers again.",
        ));
    }
    for id in changes {
        set(&mut tx, &owner, &id, input.is_transfer).await?;
    }
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
