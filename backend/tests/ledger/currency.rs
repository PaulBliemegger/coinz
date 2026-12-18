use super::*;

impl Client {
    pub(super) fn displaying(mut self, code: &'static str) -> Self {
        self.app = self.app.layer(axum::middleware::map_request(
            move |mut req: Request<Body>| async move {
                req.headers_mut()
                    .insert("x-coinz-currency", code.parse().unwrap());
                req
            },
        ));
        self
    }
    pub(super) async fn currency(&mut self, code: &str) -> StatusCode {
        self.call("PUT", "/api/currency", Some(json!({"currency":code})))
            .await
            .0
    }
}

#[tokio::test]
async fn legacy_migration_preserves_entries_and_locks_only_financial_accounts() {
    let pool = SqlitePool::connect("sqlite::memory:").await.unwrap();
    sqlx::raw_sql(include_str!("../../migrations/0001_initial.sql"))
        .execute(&pool)
        .await
        .unwrap();
    sqlx::raw_sql("INSERT INTO users(id,username,password_hash) VALUES ('a','alice',''),('b','bob','');
        INSERT INTO transactions(id,user_id,date,description,amount_cents) VALUES('t','a','2024-02-29','Test',-123);").execute(&pool).await.unwrap();
    sqlx::raw_sql(include_str!("../../migrations/0006_account_currency.sql"))
        .execute(&pool)
        .await
        .unwrap();
    let rows:Vec<(String,bool,Option<i64>)>=sqlx::query_as("SELECT currency,currency_locked,amount_cents FROM users LEFT JOIN transactions ON users.id=user_id ORDER BY users.id").fetch_all(&pool).await.unwrap();
    assert_eq!(
        rows,
        vec![
            ("EUR".into(), true, Some(-123)),
            ("EUR".into(), false, None)
        ]
    );
}

#[tokio::test]
async fn currency_change_and_first_budget_serialize() {
    let h = Harness::new().await;
    let mut a = h.client("alice").await;
    let mut b = a.clone();
    let draft = json!({"revision":0,"savings":"123","categories":[],"income":[]});
    let (change, (write, _)) = tokio::join!(
        a.currency("GBP"),
        b.call("PUT", "/api/budgets/2026-03", Some(draft))
    );
    assert!(matches!(
        (change, write),
        (StatusCode::NO_CONTENT, StatusCode::CONFLICT) | (StatusCode::CONFLICT, StatusCode::OK)
    ));
    let user = a.call("GET", "/api/session", None).await.1["user"].clone();
    assert_eq!(user["currency_locked"], write == StatusCode::OK);
    assert_eq!(
        user["currency"],
        if write == StatusCode::OK {
            "EUR"
        } else {
            "GBP"
        }
    );
}

#[tokio::test]
async fn files_and_writes_are_bound_to_the_owners_currency() {
    let h = Harness::new().await;
    let mut a = h.client("alice").await;
    let mut b = h.client("bob").await;
    let invalid = StatusCode::UNPROCESSABLE_ENTITY;
    assert_eq!(a.currency("JPY").await, invalid);
    assert_eq!(a.currency("USD").await, StatusCode::NO_CONTENT);
    assert_eq!(a.currency("GBP").await, StatusCode::CONFLICT);
    assert_eq!(
        a.call(
            "POST",
            "/api/transactions",
            Some(entry(None, "2026-01-01", "1", "expense"))
        )
        .await
        .0,
        StatusCode::CONFLICT
    );
    let mut a = a.displaying("USD");
    a.entry(None, "2026-01-01", "1,23", "expense").await;
    assert_eq!(a.currency("CHF").await, StatusCode::CONFLICT);
    let backup = backup::export(&mut a).await;
    let settings = a.call("GET", "/api/exports/settings.json", None).await.1;
    let csv = a.export_csv().await.1;
    assert_eq!(backup["currency"], "USD");
    assert_eq!(settings["currency"], "USD");
    assert_eq!(csv_records(&csv)[0][9], "USD");
    for (path, body) in [
        ("/api/backup/preview", json!({"file":backup.to_string()})),
        ("/api/settings/restore/commit", settings.clone()),
        ("/api/imports/restore/preview", json!({"csv":csv})),
        ("/api/imports/restore/commit", json!({"csv":csv})),
    ] {
        assert_eq!(b.call("POST", path, Some(body)).await.0, invalid, "{path}");
    }
    assert_eq!(b.currency("USD").await, StatusCode::NO_CONTENT);
    let mut b = b.displaying("USD");
    assert_eq!(
        b.call(
            "POST",
            "/api/settings/restore/preview",
            Some(settings_fixture())
        )
        .await
        .0,
        invalid
    );
    assert_eq!(
        b.call("POST", "/api/settings/restore/preview", Some(settings))
            .await
            .0,
        StatusCode::OK
    );
    let restore = backup::preview(&mut b, &backup).await;
    assert_eq!(
        b.call("POST", "/api/backup/restore", Some(restore)).await.0,
        StatusCode::NO_CONTENT
    );
    assert_eq!(b.currency("EUR").await, StatusCode::CONFLICT);
}

#[tokio::test]
async fn legacy_backup_requires_eur_even_if_currency_changes_after_preview() {
    let h = Harness::new().await;
    let mut source = h.client("alice").await;
    source.entry(None, "2024-02-29", "7", "expense").await;
    let mut file = backup::export(&mut source).await;
    file.as_object_mut().unwrap().remove("currency");
    let mut destination = h.client("bob").await;
    let confirmed = backup::preview(&mut destination, &file).await;
    assert_eq!(destination.currency("GBP").await, StatusCode::NO_CONTENT);
    let mut destination = destination.displaying("GBP");
    assert_eq!(
        destination
            .call("POST", "/api/backup/restore", Some(confirmed))
            .await
            .0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    let csv = source.export_csv().await.1;
    let mixed = format!(
        "{}{}",
        csv.replace(",EUR", ",GBP"),
        csv.lines().nth(1).unwrap()
    );
    assert_eq!(
        destination
            .call(
                "POST",
                "/api/imports/restore/commit",
                Some(json!({"csv":mixed}))
            )
            .await
            .0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    assert_eq!(destination.currency("EUR").await, StatusCode::NO_CONTENT);
    let mut destination = h.client("bob").await;
    let confirmed = backup::preview(&mut destination, &file).await;
    assert_eq!(
        destination
            .call("POST", "/api/backup/restore", Some(confirmed))
            .await
            .0,
        StatusCode::NO_CONTENT
    );
    let restored = backup::export(&mut destination).await;
    assert_eq!(restored["currency"], "EUR");
    assert_eq!(restored["data"]["transactions"][0]["amount_cents"], "-700");
}
