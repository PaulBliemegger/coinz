//! Local administration uses the same ownership boundary as account recovery.
use super::{fingerprint, snapshot, store::clear};
use crate::auth;
use sqlx::{SqliteConnection, SqlitePool};
use uuid::Uuid;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;

pub async fn list(pool: &SqlitePool) -> Result<Vec<String>> {
    Ok(
        sqlx::query_scalar("SELECT username FROM users ORDER BY username")
            .fetch_all(pool)
            .await?,
    )
}

#[derive(Clone, Copy)]
pub enum Action {
    Reset,
    Delete,
}

pub struct Preview {
    owner: String,
    username: String,
    action: Action,
    token: String,
    pub counts: Vec<(&'static str, usize)>,
}

pub async fn preview(pool: &SqlitePool, username: &str, action: Action) -> Result<Preview> {
    let username = auth::normalize_username(username).map_err(|error| error.1)?;
    let mut tx = pool.begin().await?;
    let result = read(&mut tx, username, action).await?;
    tx.commit().await?;
    Ok(result)
}

async fn read(conn: &mut SqliteConnection, username: String, action: Action) -> Result<Preview> {
    let (owner, version): (String, i64) =
        sqlx::query_as("SELECT id,session_version FROM users WHERE username=?")
            .bind(&username)
            .fetch_optional(&mut *conn)
            .await?
            .ok_or("No such local user.")?;
    let data = snapshot(conn, &owner).await.map_err(|e| e.1)?;
    let token = fingerprint(&owner, &version.to_string(), &data).map_err(|e| e.1)?;
    let counts = [
        ("Entries", "transactions"),
        ("Refund links", "refund_links"),
        ("Sources", "transaction_sources"),
        ("Categories and labels", "classifications"),
        ("Rules", "label_rules"),
        ("Budget months", "budget_months"),
        ("Category targets", "category_budgets"),
        ("Expected income items", "expected_income"),
        ("Income receipts", "income_receipts"),
        ("Import profiles", "import_profiles"),
        ("Import batches", "import_batches"),
        ("Import records", "import_records"),
    ]
    .map(|(label, table)| (label, data.data[table].len()))
    .to_vec();
    Ok(Preview {
        owner,
        username,
        action,
        token,
        counts,
    })
}

impl Preview {
    pub fn username(&self) -> &str {
        &self.username
    }

    pub async fn confirm(self, pool: &SqlitePool, typed: &str) -> Result<()> {
        if typed != self.username {
            return Err("Username did not match. No changes made.".into());
        }
        // Never hold the write lock while the operator reviews the preview.
        let mut tx = pool.begin_with("BEGIN IMMEDIATE").await?;
        let current = read(&mut tx, self.username, self.action).await?;
        if current.token != self.token {
            return Err("Account changed. Run the command again to review it.".into());
        }
        clear(&mut tx, &self.owner).await.map_err(|e| e.1)?;
        let change = match self.action {
            // Retire the owner ID so even an in-flight request authorized before
            // reset cannot write to the newly empty account.
            Action::Reset => {
                sqlx::query("UPDATE users SET id=?,currency='EUR',currency_locked=0,session_version=session_version+1 WHERE id=?")
                    .bind(Uuid::new_v4().to_string())
                    .bind(&self.owner)
            }
            Action::Delete => sqlx::query("DELETE FROM users WHERE id=?").bind(&self.owner),
        };
        if change.execute(&mut *tx).await?.rows_affected() != 1 {
            return Err("Account change failed. No changes made.".into());
        }
        tx.commit().await?;
        Ok(())
    }
}
