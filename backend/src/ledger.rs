use crate::{
    AppState, auth, classification, domain,
    error::{AppError, Result},
};
use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, SqlitePool};
use tower_sessions::Session;
use uuid::Uuid;

#[derive(Serialize, FromRow)]
pub struct Source {
    pub id: String,
    name: String,
    latest_transaction_date: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewSource {
    name: String,
}

async fn owned_source<'e>(db: impl sqlx::SqliteExecutor<'e>, owner: &str, id: &str) -> Result<()> {
    let exists: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM transaction_sources WHERE id = ? AND user_id = ?)",
    )
    .bind(id)
    .bind(owner)
    .fetch_one(db)
    .await?;
    if !exists {
        return Err(AppError::not_found());
    }
    Ok(())
}

pub async fn sources(State(state): State<AppState>, session: Session) -> Result<Json<Vec<Source>>> {
    let user = auth::user(&session, &state.pool).await?;
    let rows = sqlx::query_as::<_, Source>(
        "SELECT a.id, a.name, (SELECT MAX(t.date) FROM transactions t WHERE t.source_id = a.id AND t.user_id = a.user_id) AS latest_transaction_date FROM transaction_sources a WHERE a.user_id = ? ORDER BY a.created_at, a.id")
        .bind(user.id).fetch_all(&state.pool).await?;
    Ok(Json(rows))
}

pub async fn create_source(
    State(state): State<AppState>,
    session: Session,
    Json(input): Json<NewSource>,
) -> Result<(StatusCode, Json<serde_json::Value>)> {
    let user = auth::user(&session, &state.pool).await?;
    let name = domain::text(&input.name, "Source name", 80)?;
    let id = Uuid::new_v4().to_string();
    sqlx::query("INSERT INTO transaction_sources (id, user_id, name) VALUES (?, ?, ?)")
        .bind(&id)
        .bind(user.id)
        .bind(name)
        .execute(&state.pool)
        .await?;
    Ok((StatusCode::CREATED, Json(serde_json::json!({ "id": id }))))
}

#[derive(Deserialize)]
pub struct Filter {
    month: Option<String>,
    source_id: Option<String>,
}

impl Filter {
    async fn bounds(&self, pool: &SqlitePool, owner: &str) -> Result<(String, String, String)> {
        let month = self
            .month
            .clone()
            .unwrap_or_else(|| Utc::now().format("%Y-%m").to_string());
        let (start, end) = domain::month_range(&month)?;
        if let Some(id) = &self.source_id {
            owned_source(pool, owner, id).await?;
        }
        Ok((month, start, end))
    }
}

#[derive(FromRow)]
struct TransactionRow {
    revision: i64,
    id: String,
    source_id: Option<String>,
    source_name: Option<String>,
    date: String,
    description: String,
    amount_cents: i64,
    origin: String,
    purchase_id: Option<String>,
    is_transfer: bool,
    csv_linked: bool,
}

#[derive(Serialize)]
pub struct Transaction {
    revision: i64,
    category: Option<classification::Item>,
    labels: Vec<classification::Item>,
    id: String,
    source_id: Option<String>,
    source_name: Option<String>,
    date: String,
    description: String,
    amount_cents: String,
    origin: String,
    purchase_id: Option<String>,
    is_transfer: bool,
    csv_linked: bool,
}

async fn filtered_rows(
    pool: &SqlitePool,
    owner: &str,
    filter: &Filter,
) -> Result<(String, Vec<TransactionRow>)> {
    let (month, start, end) = filter.bounds(pool, owner).await?;
    let rows = sqlx::query_as::<_, TransactionRow>(
        "SELECT t.id, t.revision, t.source_id, a.name AS source_name, t.date, t.description, t.amount_cents, t.origin,t.is_transfer,t.purchase_id,
         EXISTS(SELECT 1 FROM import_records r WHERE r.user_id=t.user_id AND r.transaction_id=t.id AND r.disposition='accepted') AS csv_linked
         FROM ledger_activity t LEFT JOIN transaction_sources a ON a.id = t.source_id AND a.user_id = t.user_id
         WHERE t.user_id = ? AND t.date >= ? AND t.date < ? AND (? IS NULL OR t.source_id = ?)
         ORDER BY t.date DESC, t.created_at DESC, t.id DESC",
    )
    .bind(owner)
    .bind(start)
    .bind(end)
    .bind(&filter.source_id)
    .bind(&filter.source_id)
    .fetch_all(pool)
    .await?;
    Ok((month, rows))
}

pub async fn transactions(
    State(state): State<AppState>,
    session: Session,
    Query(filter): Query<Filter>,
) -> Result<Json<Vec<Transaction>>> {
    let user = auth::user(&session, &state.pool).await?;
    let (_, rows) = filtered_rows(&state.pool, &user.id, &filter).await?;
    let mut conn = state.pool.acquire().await?;
    let mut entries = Vec::new();
    for row in rows {
        entries.push(Transaction {
            category: classification::entry_category(&mut conn, &user.id, &row.id).await?,
            labels: classification::entry_labels(&mut conn, &user.id, &row.id).await?,
            id: row.id,
            revision: row.revision,
            source_id: row.source_id,
            source_name: row.source_name,
            date: row.date,
            description: row.description,
            amount_cents: row.amount_cents.to_string(),
            origin: row.origin,
            is_transfer: row.is_transfer,
            purchase_id: row.purchase_id,
            csv_linked: row.csv_linked,
        });
    }
    Ok(Json(entries))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewTransaction {
    purchase_id: Option<String>,
    is_transfer: Option<bool>,
    category_id: Option<String>,
    #[serde(default)]
    label_ids: Vec<String>,
    source_id: Option<String>,
    date: String,
    description: String,
    amount: String,
    kind: domain::Kind,
}

impl NewTransaction {
    async fn validate(&self, pool: &SqlitePool, owner: &str) -> Result<(String, i64)> {
        if let Some(id) = &self.source_id {
            owned_source(pool, owner, id).await?;
        }
        domain::date(&self.date)?;
        Ok((
            domain::text(&self.description, "Description", 200)?,
            self.kind.amount(&self.amount)?,
        ))
    }
}

// Keep retry identity with the live entry without trusting a client-supplied ledger ID.
fn manual_id(owner: &str, headers: &axum::http::HeaderMap) -> Result<String> {
    use sha2::{Digest, Sha256};
    let Some(key) = headers.get("idempotency-key") else {
        return Ok(Uuid::new_v4().to_string());
    };
    let key = key
        .to_str()
        .ok()
        .filter(|v| domain::canonical_reference(v))
        .ok_or_else(|| AppError::invalid("Use a UUID submission key."))?;
    let digest = Sha256::digest(format!("coinz:manual:{owner}:{key}"));
    let mut bytes = [0; 16];
    bytes.copy_from_slice(&digest[..16]);
    Ok(uuid::Builder::from_custom_bytes(bytes)
        .into_uuid()
        .to_string())
}

pub async fn create_transaction(
    State(state): State<AppState>,
    session: Session,
    headers: axum::http::HeaderMap,
    Json(input): Json<NewTransaction>,
) -> Result<(StatusCode, Json<serde_json::Value>)> {
    let user = auth::user(&session, &state.pool).await?;
    let (description, amount) = input.validate(&state.pool, &user.id).await?;
    let id = manual_id(&user.id, &headers)?;
    let mut tx = state.pool.begin_with("BEGIN IMMEDIATE").await?;
    crate::currency::check(&mut tx, &user.id, &headers).await?;
    if let Some(same) = sqlx::query_scalar::<_,bool>(
        "SELECT t.date=? AND t.amount_cents=? AND t.description=? AND t.source_id IS ? AND t.is_transfer=?
         AND t.purchase_id IS ? AND c.category_id IS ?
         FROM ledger_activity t LEFT JOIN entry_categories c ON c.user_id=t.user_id AND c.transaction_id=t.id
         WHERE t.user_id=? AND t.id=?")
        .bind(&input.date).bind(amount).bind(&description).bind(&input.source_id)
        .bind(input.is_transfer.unwrap_or(false)).bind(&input.purchase_id).bind(&input.category_id)
        .bind(&user.id).bind(&id).fetch_optional(&mut *tx).await? {
        let labels=sqlx::query_scalar::<_,String>("SELECT label_id FROM entry_labels WHERE user_id=? AND transaction_id=?")
            .bind(&user.id).bind(&id).fetch_all(&mut *tx).await?;
        if !same || labels.len()!=input.label_ids.len() || !labels.iter().all(|l|input.label_ids.contains(l)) {
            return Err(AppError::new(StatusCode::CONFLICT,"This submission was already recorded with different details. Check the ledger before adding another entry."));
        }
        return Ok((StatusCode::OK, Json(serde_json::json!({"id":id}))));
    }
    sqlx::query("INSERT INTO transactions (id, user_id, source_id, date, description, amount_cents, origin,is_transfer) VALUES (?, ?, ?, ?, ?, ?, 'manual',?)")
        .bind(&id).bind(&user.id).bind(&input.source_id).bind(input.date).bind(description).bind(amount).bind(input.is_transfer.unwrap_or(false)).execute(&mut *tx).await?;
    classification::validate_ids(&input.label_ids, true)?;
    classification::set_category(&mut tx, &user.id, &id, input.category_id.as_deref()).await?;
    for label in &input.label_ids {
        classification::change_label(&mut tx, &user.id, &id, label, true).await?;
    }
    if input.purchase_id.is_some() {
        crate::refunds::set(&mut tx, &user.id, &id, input.purchase_id.as_deref()).await?;
        crate::refunds::validate(&mut tx, &user.id).await?;
    }
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(serde_json::json!({ "id": id }))))
}

pub(crate) async fn check_revisions(
    conn: &mut sqlx::SqliteConnection,
    owner: &str,
    ids: &[String],
    headers: &axum::http::HeaderMap,
) -> Result<Vec<i64>> {
    let mut checked = Vec::with_capacity(ids.len());
    let revisions = headers
        .get("x-coinz-revisions")
        .and_then(|header| {
            serde_json::from_slice::<std::collections::HashMap<String, i64>>(header.as_bytes()).ok()
        })
        .unwrap_or_default();
    for id in ids {
        let current: i64 =
            sqlx::query_scalar("SELECT revision FROM transactions WHERE user_id=? AND id=?")
                .bind(owner)
                .bind(id)
                .fetch_optional(&mut *conn)
                .await?
                .ok_or_else(AppError::not_found)?;
        checked.push(current);
        if revisions.get(id) != Some(&current) {
            return Err(AppError::new(
                StatusCode::CONFLICT,
                "An entry changed or its revision is missing. Keep a copy of your changes and reload the ledger to review the latest entry.",
            ));
        }
    }
    Ok(checked)
}

pub async fn update_transaction(
    State(state): State<AppState>,
    session: Session,
    Path(id): Path<String>,
    headers: axum::http::HeaderMap,
    Json(input): Json<NewTransaction>,
) -> Result<StatusCode> {
    let user = auth::user(&session, &state.pool).await?;
    if input.is_transfer.is_some() || input.purchase_id.is_some() {
        return Err(AppError::invalid(
            "Use the transfer edit action to change transfer status.",
        ));
    }
    if input.category_id.is_some() || !input.label_ids.is_empty() {
        return Err(AppError::invalid(
            "Use the classification action to update categories or labels on an existing entry.",
        ));
    }
    let (description, amount) = input.validate(&state.pool, &user.id).await?;
    let mut tx = state.pool.begin_with("BEGIN IMMEDIATE").await?;
    crate::currency::check(&mut tx, &user.id, &headers).await?;
    check_revisions(&mut tx, &user.id, std::slice::from_ref(&id), &headers).await?;
    let result = sqlx::query("UPDATE transactions SET source_id = ?, date = ?, description = ?, amount_cents = ? WHERE id = ? AND user_id = ?")
        .bind(&input.source_id).bind(input.date).bind(description).bind(amount).bind(&id).bind(&user.id).execute(&mut *tx).await?;
    if result.rows_affected() == 0 {
        return Err(AppError::not_found());
    }
    crate::refunds::validate(&mut tx, &user.id).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn delete_transaction(
    State(state): State<AppState>,
    session: Session,
    Path(id): Path<String>,
    headers: axum::http::HeaderMap,
) -> Result<StatusCode> {
    let user = auth::user(&session, &state.pool).await?;
    let mut tx = state.pool.begin_with("BEGIN IMMEDIATE").await?;
    check_revisions(&mut tx, &user.id, std::slice::from_ref(&id), &headers).await?;
    crate::refunds::ensure_deletable(&mut tx, &user.id, &id).await?;
    let _deleted: String =
        sqlx::query_scalar("DELETE FROM transactions WHERE id = ? AND user_id = ? RETURNING id")
            .bind(id)
            .bind(&user.id)
            .fetch_optional(&mut *tx)
            .await?
            .ok_or_else(AppError::not_found)?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
#[serde(tag = "field", rename_all = "snake_case", deny_unknown_fields)]
pub enum ChangeField {
    Description { value: String },
    Amount { value: String, kind: domain::Kind },
    Date { value: String },
    Source { value: Option<String> },
    Transfer { value: bool },
    Refund { value: Option<String> },
}

#[derive(Deserialize)]
#[serde(untagged)]
pub enum TransactionPatch {
    Field(ChangeField),
    Editor(EditorChanges),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EditorChanges {
    #[serde(default)]
    changes: Vec<ChangeField>,
    category: Option<CategoryChange>,
    #[serde(default)]
    add_label_ids: Vec<String>,
    #[serde(default)]
    remove_label_ids: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CategoryChange {
    id: Option<String>,
}

pub async fn change_field(
    State(state): State<AppState>,
    session: Session,
    Path(id): Path<String>,
    headers: axum::http::HeaderMap,
    Json(input): Json<TransactionPatch>,
) -> Result<StatusCode> {
    let user = auth::user(&session, &state.pool).await?;
    let owner = &user.id;
    let mut tx = state.pool.begin_with("BEGIN IMMEDIATE").await?;
    crate::currency::check(&mut tx, owner, &headers).await?;
    check_revisions(&mut tx, owner, std::slice::from_ref(&id), &headers).await?;
    match input {
        TransactionPatch::Field(field) => apply_field(&mut tx, owner, &id, field).await?,
        TransactionPatch::Editor(input) => {
            let mut fields = std::collections::HashSet::new();
            for field in input.changes {
                if !fields.insert(std::mem::discriminant(&field)) {
                    return Err(AppError::invalid("Each field can be updated only once."));
                }
                apply_field(&mut tx, owner, &id, field).await?;
            }
            if let Some(category) = input.category {
                classification::set_category(&mut tx, owner, &id, category.id.as_deref()).await?;
            }
            classification::validate_ids(&input.add_label_ids, true)?;
            classification::validate_ids(&input.remove_label_ids, true)?;
            for label in &input.remove_label_ids {
                if input.add_label_ids.contains(label) {
                    return Err(AppError::invalid(
                        "A label cannot be added and removed in the same edit.",
                    ));
                }
                classification::change_label(&mut tx, owner, &id, label, false).await?;
            }
            for label in &input.add_label_ids {
                classification::change_label(&mut tx, owner, &id, label, true).await?;
            }
        }
    }
    crate::refunds::validate(&mut tx, owner).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn apply_field(
    conn: &mut sqlx::SqliteConnection,
    owner: &str,
    id: &str,
    input: ChangeField,
) -> Result<()> {
    match input {
        ChangeField::Refund { value } => {
            return crate::refunds::set(conn, owner, id, value.as_deref()).await;
        }
        ChangeField::Transfer { value } => {
            if value && sqlx::query_scalar::<_,bool>("SELECT EXISTS(SELECT 1 FROM income_receipts WHERE user_id=? AND transaction_id=?)").bind(owner).bind(id).fetch_one(&mut *conn).await?{
                return Err(AppError::invalid("Unlink the expected income receipt in Budget before marking a transfer."));
            }
            sqlx::query("UPDATE transactions SET is_transfer=? WHERE id=? AND user_id=?")
                .bind(value)
                .bind(id)
                .bind(owner)
                .execute(&mut *conn)
                .await?
        }
        ChangeField::Description { value } => {
            sqlx::query("UPDATE transactions SET description=? WHERE id=? AND user_id=?")
                .bind(domain::text(&value, "Description", 200)?)
                .bind(id)
                .bind(owner)
                .execute(&mut *conn)
                .await?
        }
        ChangeField::Amount { value, kind } => {
            sqlx::query("UPDATE transactions SET amount_cents=? WHERE id=? AND user_id=?")
                .bind(kind.amount(&value)?)
                .bind(id)
                .bind(owner)
                .execute(&mut *conn)
                .await?
        }
        ChangeField::Date { value } => {
            domain::date(&value)?;
            sqlx::query("UPDATE transactions SET date=? WHERE id=? AND user_id=?")
                .bind(value)
                .bind(id)
                .bind(owner)
                .execute(&mut *conn)
                .await?
        }
        ChangeField::Source { value } => {
            if let Some(source) = &value {
                owned_source(&mut *conn, owner, source).await?;
            }
            sqlx::query("UPDATE transactions SET source_id=? WHERE id=? AND user_id=?")
                .bind(value)
                .bind(id)
                .bind(owner)
                .execute(&mut *conn)
                .await?
        }
    };
    Ok(())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BulkDelete {
    ids: Vec<String>,
}

pub async fn bulk_delete(
    State(state): State<AppState>,
    session: Session,
    headers: axum::http::HeaderMap,
    Json(input): Json<BulkDelete>,
) -> Result<StatusCode> {
    let user = auth::user(&session, &state.pool).await?;
    let unique = input.ids.iter().collect::<std::collections::HashSet<_>>();
    if input.ids.is_empty() || input.ids.len() > 100 || unique.len() != input.ids.len() {
        return Err(AppError::invalid(
            "Select between 1 and 100 distinct entries per deletion.",
        ));
    }
    let mut tx = state.pool.begin_with("BEGIN IMMEDIATE").await?;
    check_revisions(&mut tx, &user.id, &input.ids, &headers).await?;
    for id in input.ids {
        crate::refunds::ensure_deletable(&mut tx, &user.id, &id).await?;
        let result = sqlx::query("DELETE FROM transactions WHERE id=? AND user_id=?")
            .bind(id)
            .bind(&user.id)
            .execute(&mut *tx)
            .await?;
        if result.rows_affected() != 1 {
            return Err(AppError::not_found());
        }
    }
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Serialize, FromRow)]
pub struct Provenance {
    source_name: String,
    record_number: i64,
    date: String,
    description: String,
    amount_cents: String,
}

pub async fn provenance(
    State(state): State<AppState>,
    session: Session,
    Path(id): Path<String>,
) -> Result<Json<Vec<Provenance>>> {
    let user = auth::user(&session, &state.pool).await?;
    let owned: bool =
        sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM transactions WHERE id=? AND user_id=?)")
            .bind(&id)
            .bind(&user.id)
            .fetch_one(&state.pool)
            .await?;
    if !owned {
        return Err(AppError::not_found());
    }
    let rows = sqlx::query_as::<_,Provenance>("SELECT COALESCE(s.name,'Not specified') AS source_name,r.record_number,r.date,r.description,CAST(r.amount_cents AS TEXT) AS amount_cents FROM import_records r LEFT JOIN transaction_sources s ON s.id=r.source_id AND s.user_id=r.user_id WHERE r.user_id=? AND r.transaction_id=? AND r.disposition='accepted' ORDER BY r.created_at,r.file_hash,r.record_number LIMIT 20")
        .bind(&user.id).bind(id).fetch_all(&state.pool).await?;
    Ok(Json(rows))
}

#[derive(Serialize)]
pub struct Summary {
    month: String,
    income_cents: String,
    spending_cents: String,
    net_cents: String,
    transaction_count: usize,
}

pub async fn summary(
    State(state): State<AppState>,
    session: Session,
    Query(filter): Query<Filter>,
) -> Result<Json<Summary>> {
    let user = auth::user(&session, &state.pool).await?;
    let (month, rows) = filtered_rows(&state.pool, &user.id, &filter).await?;
    let income = domain::checked_total(
        rows.iter()
            .filter(|row| !row.is_transfer && row.purchase_id.is_none() && row.amount_cents > 0)
            .map(|row| row.amount_cents),
    )?;
    let spending = domain::checked_total(
        rows.iter()
            .filter(|row| !row.is_transfer && (row.purchase_id.is_some() || row.amount_cents < 0))
            .map(|row| -row.amount_cents),
    )?;
    let net = domain::net(income, spending)?;
    Ok(Json(Summary {
        month,
        income_cents: income.to_string(),
        spending_cents: spending.to_string(),
        net_cents: net.to_string(),
        transaction_count: rows.len(),
    }))
}
