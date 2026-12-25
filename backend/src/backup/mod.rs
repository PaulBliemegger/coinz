pub mod accounts;
mod store;
use crate::{
    AppState, auth,
    error::{AppError, Result},
};
use axum::{
    Json,
    extract::State,
    http::{StatusCode, header},
    response::{IntoResponse, Response},
};
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sqlx::{Connection, SqliteConnection};
use store::{Backup, snapshot};
use tower_sessions::Session;

const LIMIT: usize = 32 * 1024 * 1024;
// A JSON string envelope preserves the uploaded bytes, including duplicate keys.
pub const REQUEST_LIMIT: usize = 2 * LIMIT + 1024;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Upload {
    file: String,
}
impl Upload {
    fn parse(&self) -> Result<Backup> {
        if self.file.len() > LIMIT {
            return Err(AppError::invalid("Choose a backup of at most 32 MiB."));
        }
        serde_json::from_str(&self.file)
            .map(Backup::with_legacy_defaults)
            .map_err(|_| AppError::invalid("Choose a valid Coinz account backup JSON file."))
    }
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Confirmation {
    file: String,
    token: String,
    confirm_replace: bool,
}

async fn validate(backup: &Backup) -> Result<()> {
    let mut scratch = SqliteConnection::connect("sqlite::memory:").await?;
    sqlx::migrate!("./migrations")
        .run_direct(&mut scratch)
        .await
        .map_err(AppError::internal)?;
    sqlx::query("INSERT INTO users(id,username,password_hash) VALUES('preview','preview','')")
        .execute(&mut scratch)
        .await?;
    backup.replace(&mut scratch, "preview").await
}

pub async fn export(State(state): State<AppState>, session: Session) -> Result<Response> {
    let owner = auth::user(&session, &state.pool).await?.id;
    let mut tx = state.pool.begin().await?;
    let backup = snapshot(&mut tx, &owner).await?;
    tx.commit().await?;
    let bytes = serde_json::to_vec(&backup).map_err(AppError::internal)?;
    if bytes.len() > LIMIT {
        return Err(AppError::invalid(
            "Backup exceeds 32 MiB. No partial backup was produced.",
        ));
    }
    validate(&backup).await?;
    Ok((
        [
            (header::CONTENT_TYPE, "application/json; charset=utf-8"),
            (
                header::CONTENT_DISPOSITION,
                "attachment; filename=\"coinz-backup.json\"",
            ),
        ],
        bytes,
    )
        .into_response())
}

fn fingerprint(owner: &str, file: &str, current: &Backup) -> Result<String> {
    let mut digest = Sha256::new();
    digest.update(owner);
    digest.update(Sha256::digest(file.as_bytes()));
    serde_json::to_writer(&mut digest, current).map_err(AppError::internal)?;
    Ok(format!("{:x}", digest.finalize()))
}

pub async fn preview(
    State(state): State<AppState>,
    session: Session,
    Json(upload): Json<Upload>,
) -> Result<Json<Value>> {
    let owner = auth::user(&session, &state.pool).await?.id;
    let backup = upload.parse()?;
    validate(&backup).await?;
    let mut tx = state.pool.begin().await?;
    let current = snapshot(&mut tx, &owner).await?;
    crate::currency::matches_file(&current.currency, &backup.currency)?;
    tx.commit().await?;
    Ok(Json(json!({
        "token":fingerprint(&owner,&upload.file,&current)?,
        "current_entries":current.data["transactions"].len(),
        "entries":backup.data["transactions"].len(),
        "sources":backup.data["transaction_sources"].len(),
        "classifications":backup.data["classifications"].len(),
        "profiles":backup.data["import_profiles"].len(),
        "rules":backup.data["label_rules"].len(),
        "months":backup.data["budget_months"].len(),
        "receipts":backup.data["income_receipts"].len(),
        "batches":backup.data["import_batches"].len(),
    })))
}
pub async fn restore(
    State(state): State<AppState>,
    session: Session,
    Json(input): Json<Confirmation>,
) -> Result<StatusCode> {
    let owner = auth::user(&session, &state.pool).await?.id;
    if !input.confirm_replace {
        return Err(AppError::invalid(
            "Confirm replacement of the current account data.",
        ));
    }
    let upload = Upload { file: input.file };
    let backup = upload.parse()?;
    let mut tx = state.pool.begin_with("BEGIN IMMEDIATE").await?;
    let current = snapshot(&mut tx, &owner).await?;
    crate::currency::matches_file(&current.currency, &backup.currency)?;
    if fingerprint(&owner, &upload.file, &current)? != input.token {
        return Err(AppError::new(
            StatusCode::CONFLICT,
            "The account or backup changed. Preview the file again.",
        ));
    }
    backup.replace(&mut tx, &owner).await?;
    current.invalidate_drafts(&mut tx, &owner).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
