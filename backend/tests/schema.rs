use coinz::db;
use sqlx::{
    SqlitePool,
    migrate::{MigrateError, Migration},
    sqlite::SqliteConnectOptions,
};
use std::borrow::Cow;

#[test]
fn embedded_migrations_use_lf_for_stable_checksums() {
    for migration in sqlx::migrate!("./migrations").iter() {
        assert!(
            !migration.sql.contains('\r'),
            "Migration {} must use LF: SQLx hashes raw bytes.",
            migration.version
        );
    }
}

#[tokio::test]
async fn fresh_schema_reopens_without_losing_data_or_creating_retired_tables() {
    let directory = tempfile::tempdir().unwrap();
    let pool = db::connect(directory.path()).await.unwrap();
    sqlx::query("INSERT INTO users(id,username,password_hash) VALUES('u','synthetic','unused-synthetic-hash')").execute(&pool).await.unwrap();
    sqlx::query("INSERT INTO transactions(id,user_id,date,description,amount_cents,origin) VALUES('t','u','2026-11-01','Synthetic source-free entry',-1234,'manual')").execute(&pool).await.unwrap();
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM _sqlx_migrations")
            .fetch_one(&pool)
            .await
            .unwrap(),
        sqlx::migrate!("./migrations").iter().count() as i64
    );
    pool.close().await;

    let reopened = db::connect(directory.path()).await.unwrap();
    let entry: (String, i64, Option<String>) =
        sqlx::query_as("SELECT description,amount_cents,source_id FROM transactions WHERE id='t'")
            .fetch_one(&reopened)
            .await
            .unwrap();
    assert_eq!(entry, ("Synthetic source-free entry".into(), -1234, None));
    assert_eq!(sqlx::query_scalar::<_,i64>("SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name IN ('accounts','balance_snapshots','legacy_opening_balances')").fetch_one(&reopened).await.unwrap(),0);
    assert!(
        sqlx::query("PRAGMA foreign_key_check")
            .fetch_all(&reopened)
            .await
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        sqlx::query_scalar::<_, String>("PRAGMA integrity_check")
            .fetch_one(&reopened)
            .await
            .unwrap(),
        "ok"
    );
}

#[tokio::test]
async fn onboarding_migration_preserves_existing_accounts_and_historical_entries() {
    let directory = tempfile::tempdir().unwrap();
    let options = SqliteConnectOptions::new()
        .filename(directory.path().join("coinz.sqlite3"))
        .create_if_missing(true);
    let pool = SqlitePool::connect_with(options).await.unwrap();
    let mut baseline = sqlx::migrate!("./migrations");
    baseline
        .migrations
        .to_mut()
        .retain(|migration| migration.version == 1);
    baseline.run(&pool).await.unwrap();
    sqlx::query("INSERT INTO users(id,username,password_hash) VALUES('u','synthetic','unused-synthetic-hash')").execute(&pool).await.unwrap();
    sqlx::query("INSERT INTO transactions(id,user_id,date,description,amount_cents) VALUES('t','u','2026-03-01','Synthetic existing entry',-1200)").execute(&pool).await.unwrap();
    pool.close().await;

    let upgraded = db::connect(directory.path()).await.unwrap();
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT amount_cents FROM transactions WHERE user_id='u'")
            .fetch_one(&upgraded)
            .await
            .unwrap(),
        -1200
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM account_onboarding WHERE user_id='u'")
            .fetch_one(&upgraded)
            .await
            .unwrap(),
        0
    );
}

#[tokio::test]
async fn incompatible_history_is_rejected_without_resetting_existing_data() {
    let directory = tempfile::tempdir().unwrap();
    let options = SqliteConnectOptions::new()
        .filename(directory.path().join("coinz.sqlite3"))
        .create_if_missing(true);
    let pool = SqlitePool::connect_with(options.clone()).await.unwrap();
    let mut old = sqlx::migrate!("./migrations");
    old.migrations = Cow::Owned(vec![Migration::new(
        1,
        "synthetic previous baseline".into(),
        sqlx::migrate::MigrationType::Simple,
        "CREATE TABLE synthetic_marker (value TEXT); INSERT INTO synthetic_marker VALUES ('preserve me');".into(),
        false,
    )]);
    old.run(&pool).await.unwrap();
    pool.close().await;

    let error = db::connect(directory.path()).await.unwrap_err();
    assert!(matches!(
        error.downcast_ref::<MigrateError>(),
        Some(MigrateError::VersionMismatch(1))
    ));
    let unchanged = SqlitePool::connect_with(options).await.unwrap();
    assert_eq!(
        sqlx::query_scalar::<_, String>("SELECT value FROM synthetic_marker")
            .fetch_one(&unchanged)
            .await
            .unwrap(),
        "preserve me"
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>(
            "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='users'"
        )
        .fetch_one(&unchanged)
        .await
        .unwrap(),
        0
    );
}

#[tokio::test]
async fn upgrading_onboarding_schema_preserves_history_and_never_infers_treatment() {
    let directory = tempfile::tempdir().unwrap();
    let options = SqliteConnectOptions::new()
        .filename(directory.path().join("coinz.sqlite3"))
        .create_if_missing(true);
    let pool = SqlitePool::connect_with(options).await.unwrap();
    let mut previous = sqlx::migrate!("./migrations");
    previous.migrations.to_mut().retain(|m| m.version <= 2);
    previous.run(&pool).await.unwrap();
    sqlx::raw_sql("INSERT INTO users(id,username,password_hash) VALUES('u','fixture','synthetic');
        INSERT INTO account_onboarding(user_id,step,deferred) VALUES('u','complete',0);
        INSERT INTO transactions(id,user_id,date,description,amount_cents,origin,revision) VALUES('t','u','2026-01-10','Transfer refund',12345,'csv',3);
        INSERT INTO import_batches(id,user_id,filename,added) VALUES('b','u','synthetic.csv',1);
        INSERT INTO import_batch_entries(batch_id,user_id,transaction_id,role,revision) VALUES('b','u','t','added',1);
        INSERT INTO budget_months(user_id,month,savings_cents) VALUES('u','2026-01',678);").execute(&pool).await.unwrap();
    pool.close().await;
    let upgraded = db::connect(directory.path()).await.unwrap();
    let row:(i64,bool,Option<String>,i64,i64,i64,i64,String)=sqlx::query_as(
        "SELECT t.amount_cents,t.is_transfer,t.purchase_id,t.revision,b.revision,m.savings_cents,u.session_version,o.step
         FROM reportable_transactions t JOIN users u ON u.id=t.user_id
         JOIN account_onboarding o ON o.user_id=u.id JOIN import_batch_entries b ON b.transaction_id=t.id AND b.user_id=t.user_id
         JOIN budget_months m ON m.user_id=u.id WHERE t.id='t'").fetch_one(&upgraded).await.unwrap();
    assert_eq!(
        row,
        (12345, false, None, 3, 1, 678, 0, "complete".to_owned())
    );
    assert!(
        sqlx::query("PRAGMA foreign_key_check")
            .fetch_all(&upgraded)
            .await
            .unwrap()
            .is_empty()
    );
}
