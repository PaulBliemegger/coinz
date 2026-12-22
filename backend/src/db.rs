use sqlx::{
    ConnectOptions, Connection, SqlitePool,
    migrate::Migrate,
    sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions},
};
use std::{path::Path, time::Duration};

pub async fn connect(
    directory: &Path,
) -> Result<SqlitePool, Box<dyn std::error::Error + Send + Sync>> {
    std::fs::create_dir_all(directory)?;
    let options = SqliteConnectOptions::new()
        .filename(directory.join("coinz.sqlite3"))
        .create_if_missing(true)
        .foreign_keys(true)
        .busy_timeout(Duration::from_secs(5));
    // WAL changes the file header. Validate history before enabling it, and
    // roll back SQLx metadata creation if the file belongs to another schema.
    let mut connection = options.connect().await?;
    let mut tx = connection.begin_with("BEGIN IMMEDIATE").await?;
    tx.ensure_migrations_table().await?;
    let untracked: bool = sqlx::query_scalar(
        "SELECT NOT EXISTS(SELECT 1 FROM _sqlx_migrations WHERE version=1)
            AND EXISTS(SELECT 1 FROM sqlite_schema
                       WHERE name NOT GLOB 'sqlite_*' AND name <> '_sqlx_migrations')",
    )
    .fetch_one(&mut *tx)
    .await?;
    if untracked {
        return Err("Missing Coinz migration baseline. Check the database and app version.".into());
    }
    sqlx::migrate!("./migrations").run(&mut *tx).await?;
    tx.commit().await?;
    connection.close().await?;

    let pool = SqlitePoolOptions::new()
        .max_connections(5)
        .connect_with(options.journal_mode(SqliteJournalMode::Wal))
        .await?;
    Ok(pool)
}
