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

    let file = directory.path().join("coinz.sqlite3");
    let before = std::fs::read(&file).unwrap();
    let error = db::connect(directory.path()).await.unwrap_err();
    assert!(matches!(
        error.downcast_ref::<MigrateError>(),
        Some(MigrateError::VersionMismatch(1))
    ));
    assert_eq!(std::fs::read(&file).unwrap(), before);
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

    // A longer development history also has versions absent from the binary.
    sqlx::query(
        "INSERT INTO _sqlx_migrations(version,description,success,checksum,execution_time)
         SELECT 6,'later development migration',1,checksum,0 FROM _sqlx_migrations WHERE version=1",
    )
    .execute(&unchanged)
    .await
    .unwrap();
    unchanged.close().await;
    let before = std::fs::read(&file).unwrap();
    let error = db::connect(directory.path()).await.unwrap_err();
    assert!(matches!(
        error.downcast_ref::<MigrateError>(),
        Some(MigrateError::VersionMissing(6))
    ));
    assert_eq!(std::fs::read(file).unwrap(), before);
}

#[tokio::test]
async fn untracked_database_is_never_adopted() {
    let directory = tempfile::tempdir().unwrap();
    let file = directory.path().join("coinz.sqlite3");
    let pool = SqlitePool::connect_with(
        SqliteConnectOptions::new()
            .filename(&file)
            .create_if_missing(true),
    )
    .await
    .unwrap();
    sqlx::raw_sql("CREATE TABLE unrelated(value TEXT); INSERT INTO unrelated VALUES('keep');")
        .execute(&pool)
        .await
        .unwrap();
    pool.close().await;
    let before = std::fs::read(&file).unwrap();
    db::connect(directory.path()).await.unwrap_err();
    assert_eq!(std::fs::read(file).unwrap(), before);
}

#[tokio::test]
async fn baseline_locks_each_financial_write_path_only_for_its_owner() {
    let directory = tempfile::tempdir().unwrap();
    let pool = db::connect(directory.path()).await.unwrap();
    sqlx::raw_sql(
        "
        INSERT INTO users(id,username,password_hash) VALUES
            ('a','alice',''),('b','bob',''),('c','cam',''),('d','dan','');
        INSERT INTO account_onboarding(user_id,step,deferred) VALUES('d','complete',0);
        INSERT INTO transactions(id,user_id,date,description,amount_cents)
            VALUES('t','a','2026-01-10','Entry',12345);
        INSERT INTO budget_months(user_id,month,savings_cents) VALUES('b','2026-01',678);
        INSERT INTO import_batches(id,user_id,filename,added) VALUES('i','c','synthetic.csv',0);
        DELETE FROM import_batches;
        DELETE FROM budget_months;
        DELETE FROM transactions;
    ",
    )
    .execute(&pool)
    .await
    .unwrap();
    let users: Vec<(String, String, bool, i64)> =
        sqlx::query_as("SELECT id,currency,currency_locked,session_version FROM users ORDER BY id")
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(users.len(), 4);
    for (id, currency, locked, version) in users {
        assert_eq!(currency, "EUR");
        assert_eq!(locked, id != "d");
        assert_eq!(version, 0);
    }
}

#[tokio::test]
async fn refund_links_enforce_ownership_and_track_both_revisions() {
    let directory = tempfile::tempdir().unwrap();
    let pool = db::connect(directory.path()).await.unwrap();
    sqlx::raw_sql(
        "
        INSERT INTO users(id,username,password_hash) VALUES ('a','alice',''),('b','bob','');
        INSERT INTO transactions(id,user_id,date,description,amount_cents) VALUES
            ('p','a','2026-01-10','Purchase',-500),
            ('r','a','2026-01-11','Refund',100),
            ('x','b','2026-01-10','Other',-500);
    ",
    )
    .execute(&pool)
    .await
    .unwrap();
    let error = sqlx::query("INSERT INTO refund_links VALUES('a','r','x')")
        .execute(&pool)
        .await
        .unwrap_err();
    assert!(
        error
            .as_database_error()
            .unwrap()
            .is_foreign_key_violation()
    );
    sqlx::query("INSERT INTO refund_links VALUES('a','r','p')")
        .execute(&pool)
        .await
        .unwrap();
    let rows: Vec<(String, i64, bool)> = sqlx::query_as(
        "SELECT category_entry_id,revision,is_spending
         FROM reportable_transactions WHERE user_id='a'",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(rows, vec![("p".into(), 1, true); 2]);
    sqlx::raw_sql("DELETE FROM refund_links; UPDATE transactions SET is_transfer=1 WHERE id='r';")
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT revision FROM ledger_activity WHERE id='r'")
            .fetch_one(&pool)
            .await
            .unwrap(),
        3
    );
    assert_eq!(
        sqlx::query_scalar::<_, String>("SELECT id FROM reportable_transactions WHERE user_id='a'")
            .fetch_all(&pool)
            .await
            .unwrap(),
        ["p"]
    );
}

#[tokio::test]
async fn existing_rules_do_not_gain_transfer_actions_on_upgrade() {
    let directory = tempfile::tempdir().unwrap();
    let options = SqliteConnectOptions::new()
        .filename(directory.path().join("coinz.sqlite3"))
        .create_if_missing(true);
    let pool = SqlitePool::connect_with(options).await.unwrap();
    let mut baseline = sqlx::migrate!("./migrations");
    baseline.migrations.to_mut().retain(|m| m.version == 1);
    baseline.run(&pool).await.unwrap();
    sqlx::query("INSERT INTO users(id,username,password_hash) VALUES('u','synthetic','unused-synthetic-hash')").execute(&pool).await.unwrap();
    sqlx::query("INSERT INTO classifications(id,user_id,name,name_key,kind,color) VALUES('c','u','Travel','travel','category','sage')").execute(&pool).await.unwrap();
    sqlx::query("INSERT INTO label_rules(id,user_id,name,operator,pattern,category_id,enabled) VALUES('r','u','Train','contains','rail','c',1)").execute(&pool).await.unwrap();
    pool.close().await;
    let upgraded = db::connect(directory.path()).await.unwrap();
    let row: (bool, bool, String) =
        sqlx::query_as("SELECT enabled,mark_transfer,category_id FROM label_rules WHERE id='r'")
            .fetch_one(&upgraded)
            .await
            .unwrap();
    assert_eq!(row, (true, false, "c".into()));
}

#[tokio::test]
async fn label_colour_upgrade_preserves_classifications_and_references() {
    let directory = tempfile::tempdir().unwrap();
    let options = SqliteConnectOptions::new()
        .filename(directory.path().join("coinz.sqlite3"))
        .create_if_missing(true);
    let pool = SqlitePool::connect_with(options).await.unwrap();
    let mut before = sqlx::migrate!("./migrations");
    before.migrations.to_mut().retain(|m| m.version <= 2);
    before.run(&pool).await.unwrap();
    sqlx::raw_sql(
        "INSERT INTO users(id,username,password_hash) VALUES('u','synthetic','unused-synthetic-hash');
         INSERT INTO classifications(id,user_id,name,name_key,kind,color,archived)
           VALUES('c','u','Travel','travel','category','sage',0),
                 ('l','u','Weekend','weekend','label','blue',1);
         INSERT INTO transactions(id,user_id,date,description,amount_cents,origin)
           VALUES('t','u','2026-11-01','Synthetic train trip',-1400,'manual');
         INSERT INTO entry_labels(transaction_id,user_id,label_id) VALUES('t','u','l');
         INSERT INTO label_rules(id,user_id,name,operator,pattern,category_id,enabled)
           VALUES('r','u','Train','contains','rail','c',0);
         INSERT INTO label_rule_labels(rule_id,user_id,label_id) VALUES('r','u','l');",
    )
    .execute(&pool)
    .await
    .unwrap();
    let revision: i64 = sqlx::query_scalar("SELECT revision FROM transactions WHERE id='t'")
        .fetch_one(&pool)
        .await
        .unwrap();
    pool.close().await;

    let upgraded = db::connect(directory.path()).await.unwrap();
    let (colour, archived, current_revision, label): (String, bool, i64, String) = sqlx::query_as(
        "SELECT c.color, c.archived, t.revision, rl.label_id
             FROM classifications c
             JOIN entry_labels e ON e.label_id=c.id
             JOIN transactions t ON t.id=e.transaction_id
             JOIN label_rule_labels rl ON rl.label_id=c.id
             WHERE c.id='l' AND t.id='t' AND rl.rule_id='r'",
    )
    .fetch_one(&upgraded)
    .await
    .unwrap();
    assert_eq!(
        (colour.as_str(), archived, current_revision, label.as_str()),
        ("blue", true, revision, "l")
    );
    assert!(
        sqlx::query("PRAGMA foreign_key_check")
            .fetch_all(&upgraded)
            .await
            .unwrap()
            .is_empty()
    );
    assert!(
        sqlx::query("UPDATE classifications SET color='teal' WHERE id='l'")
            .execute(&upgraded)
            .await
            .is_ok()
    );
    assert!(
        sqlx::query("UPDATE classifications SET color='teal' WHERE id='c'")
            .execute(&upgraded)
            .await
            .is_err()
    );
    assert!(
        sqlx::query("UPDATE classifications SET color='unknown' WHERE id='l'")
            .execute(&upgraded)
            .await
            .is_err()
    );
}
