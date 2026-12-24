use crate::{
    AppState, auth,
    error::{AppError, Result},
};
use axum::{
    Json,
    extract::State,
    http::{HeaderMap, StatusCode},
};
use sqlx::SqliteConnection;
use tower_sessions::Session;

pub fn euro() -> String {
    "EUR".into()
}

pub async fn current(conn: &mut SqliteConnection, owner: &str) -> Result<String> {
    sqlx::query_scalar("SELECT currency FROM users WHERE id=?")
        .bind(owner)
        .fetch_optional(conn)
        .await?
        .ok_or_else(AppError::unauthorized)
}

pub fn matches_file(account: &str, file: &str) -> Result<()> {
    if account != file {
        return Err(AppError::invalid(format!(
            "Choose a {account} file. Legacy Coinz files use EUR. Currency conversion is unavailable."
        )));
    }
    Ok(())
}

// Check the unit the client actually displayed under the same lock as the write.
// Clients predating currency selection only ever entered EUR.
pub async fn check(
    conn: &mut SqliteConnection,
    owner: &str,
    headers: &HeaderMap,
) -> Result<String> {
    let currency = current(conn, owner).await?;
    if headers
        .get("x-coinz-currency")
        .map_or(currency == "EUR", |value| value == currency.as_str())
    {
        return Ok(currency);
    }
    Err(changed())
}

pub fn changed() -> AppError {
    AppError::new(
        StatusCode::CONFLICT,
        "Account currency changed. Reload before continuing.",
    )
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Choice {
    currency: String,
}

pub async fn change(
    State(state): State<AppState>,
    session: Session,
    headers: HeaderMap,
    Json(choice): Json<Choice>,
) -> Result<StatusCode> {
    let user = auth::user(&session, &state.pool).await?;
    if !matches!(choice.currency.as_str(), "EUR" | "USD" | "GBP" | "CHF") {
        return Err(AppError::invalid("Choose EUR, USD, GBP or CHF."));
    }
    let mut tx = state.pool.begin_with("BEGIN IMMEDIATE").await?;
    check(&mut tx, &user.id, &headers).await?;
    let result = sqlx::query("UPDATE users SET currency=? WHERE id=? AND currency_locked=0")
        .bind(choice.currency)
        .bind(user.id)
        .execute(&mut *tx)
        .await?;
    if result.rows_affected() != 1 {
        return Err(AppError::new(
            StatusCode::CONFLICT,
            "Currency is locked after financial data is saved.",
        ));
    }
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
