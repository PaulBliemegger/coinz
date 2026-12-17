use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode},
};
use coinz::{Config, auth, db};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use sqlx::SqlitePool;
use tempfile::TempDir;
use tower::ServiceExt;

const PASSWORD: &str = "synthetic-test-password";
const ORIGIN: &str = "http://coinz.test";

struct Harness {
    _directory: TempDir,
    pool: SqlitePool,
    app: Router,
}

impl Harness {
    async fn new() -> Self {
        let directory = tempfile::tempdir().unwrap();
        let pool = db::connect(directory.path()).await.unwrap();
        auth::create_user(&pool, "alice", PASSWORD).await.unwrap();
        auth::create_user(&pool, "bob", PASSWORD).await.unwrap();
        let app = coinz::app(pool.clone(), config()).await.unwrap();
        Self {
            _directory: directory,
            pool,
            app,
        }
    }
    async fn client(&self, username: &str) -> Client {
        let mut client = Client {
            app: self.app.clone(),
            cookie: None,
            csrf: None,
        };
        assert_eq!(
            client.call("GET", "/api/session", None).await.0,
            StatusCode::OK
        );
        let (status, _) = client
            .call(
                "POST",
                "/api/login",
                Some(json!({ "username": username, "password": PASSWORD })),
            )
            .await;
        assert_eq!(status, StatusCode::OK);
        client
    }
}

fn config() -> Config {
    Config {
        origin: ORIGIN.into(),
        secure_cookie: false,
        static_dir: "/missing-static-dir".into(),
    }
}

#[derive(Clone)]
struct Client {
    app: Router,
    cookie: Option<String>,
    csrf: Option<String>,
}

impl Client {
    async fn call(&mut self, method: &str, path: &str, data: Option<Value>) -> (StatusCode, Value) {
        self.send(method, path, data, true, ORIGIN).await
    }
    async fn send(
        &mut self,
        method: &str,
        path: &str,
        data: Option<Value>,
        csrf: bool,
        origin: &str,
    ) -> (StatusCode, Value) {
        let mut request = Request::builder()
            .method(method)
            .uri(path)
            .header("origin", origin);
        if let Some(cookie) = &self.cookie {
            request = request.header("cookie", cookie);
        }
        if csrf && let Some(token) = &self.csrf {
            request = request.header("x-csrf-token", token);
        }
        let body = if let Some(data) = data {
            request = request.header("content-type", "application/json");
            Body::from(data.to_string())
        } else {
            Body::empty()
        };
        let response = self
            .app
            .clone()
            .oneshot(request.body(body).unwrap())
            .await
            .unwrap();
        let status = response.status();
        assert_eq!(response.headers()["cache-control"], "no-store");
        for value in response.headers().get_all("set-cookie") {
            let value = value.to_str().unwrap();
            if !value.starts_with("coinz_session=;") {
                assert!(value.contains("HttpOnly"));
                assert!(value.contains("SameSite=Strict"));
            }
            self.cookie = Some(value.split(';').next().unwrap().to_owned());
        }
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        let value: Value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
        if let Some(token) = value["csrf_token"].as_str() {
            self.csrf = Some(token.into());
        }
        (status, value)
    }
    async fn source(&mut self, name: &str) -> String {
        let (status, value) = self
            .call("POST", "/api/sources", Some(json!({"name":name})))
            .await;
        assert_eq!(status, StatusCode::CREATED, "{value}");
        value["id"].as_str().unwrap().into()
    }
    async fn entry(
        &mut self,
        source: Option<&str>,
        date: &str,
        amount: &str,
        kind: &str,
    ) -> String {
        let (status, value) = self
            .call(
                "POST",
                "/api/transactions",
                Some(entry(source, date, amount, kind)),
            )
            .await;
        assert_eq!(status, StatusCode::CREATED, "{value}");
        value["id"].as_str().unwrap().into()
    }
}

fn entry(source: Option<&str>, date: &str, amount: &str, kind: &str) -> Value {
    json!({ "source_id": source, "date": date, "amount": amount, "kind": kind, "description": "Synthetic entry" })
}

#[tokio::test]
async fn onboarding_resumes_across_sessions_and_saves_starters_atomically() {
    let h = Harness::new().await;
    let mut alice = h.client("alice").await;
    let mut bob = h.client("bob").await;
    let path = "/api/onboarding";
    let first = alice.call("GET", path, None).await.1;
    assert_eq!(first["step"], "appearance");
    assert_eq!(first["can_restore"], true);
    assert_eq!(first["deferred"], false);
    let select_palette = json!({"action":"appearance", "palette":"clay"});
    assert_eq!(
        alice
            .send("POST", path, Some(select_palette.clone()), false, ORIGIN)
            .await
            .0,
        StatusCode::FORBIDDEN
    );
    let (status, current) = alice.call("POST", path, Some(select_palette)).await;
    assert_eq!(status, StatusCode::OK, "{current}");
    assert_eq!(current["step"], "settings");
    assert_eq!(current["palette"], "clay");
    assert_eq!(
        alice
            .call("POST", path, Some(json!({"action":"defer"})))
            .await
            .1["deferred"],
        true
    );
    assert_eq!(
        alice
            .call("GET", "/api/dashboard?month=2026-03", None)
            .await
            .0,
        StatusCode::OK
    );
    let mut other_device = h.client("alice").await;
    let paused = other_device.call("GET", path, None).await.1;
    assert_eq!(paused["step"], "settings");
    assert_eq!(paused["palette"], "clay");
    assert_eq!(paused["deferred"], true);
    assert_eq!(bob.call("GET", path, None).await.1, first);
    assert_eq!(
        other_device
            .call("POST", path, Some(json!({"action":"resume"})))
            .await
            .1["deferred"],
        false
    );
    assert_eq!(
        other_device
            .call("POST", path, Some(json!({"action":"start_fresh"})))
            .await
            .1["step"],
        "starters"
    );
    let invalid = json!({"action":"apply_starters", "categories":["Groceries"], "labels":[""]});
    assert_eq!(
        other_device.call("POST", path, Some(invalid)).await.0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    assert_eq!(alice.call("GET", path, None).await.1["step"], "starters");
    assert_eq!(
        alice.call("GET", "/api/classification", None).await.1,
        json!({"categories": [], "labels": [], "setup_complete": false})
    );
    let selected =
        json!({"action":"apply_starters", "categories":["Groceries"], "labels":["Essential"]});
    let (status, completed) = other_device
        .call("POST", path, Some(selected.clone()))
        .await;
    assert_eq!(status, StatusCode::OK, "{completed}");
    assert_eq!(completed["step"], "complete");
    assert_eq!(
        other_device.call("POST", path, Some(selected)).await.1,
        completed
    );
    assert_eq!(
        h.client("alice").await.call("GET", path, None).await.1,
        completed
    );
    let catalog = alice.call("GET", "/api/classification", None).await.1;
    assert_eq!(catalog["categories"].as_array().unwrap().len(), 1);
    assert_eq!(catalog["categories"][0]["name"], "Groceries");
    assert_eq!(catalog["labels"][0]["name"], "Essential");
    assert_eq!(catalog["setup_complete"], true);
}

#[tokio::test]
async fn onboarding_atomically_records_even_an_empty_settings_restore_and_protects_existing_setup()
{
    let h = Harness::new().await;
    let mut alice = h.client("alice").await;
    let mut bob = h.client("bob").await;
    let path = "/api/onboarding";
    let commit = "/api/onboarding/restore-settings";
    let empty_settings = alice
        .call("GET", "/api/exports/settings.json", None)
        .await
        .1;
    let choose = json!({"action":"appearance", "palette":"sage"});
    alice.call("POST", path, Some(choose.clone())).await;
    let mut bad_format = empty_settings.clone();
    bad_format["version"] = json!(2);
    let (status, _) = alice.call("POST", commit, Some(bad_format)).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(alice.call("GET", path, None).await.1["step"], "settings");
    assert_eq!(
        alice
            .call(
                "POST",
                "/api/settings/restore/preview",
                Some(empty_settings.clone())
            )
            .await
            .0,
        StatusCode::OK
    );
    assert_eq!(alice.call("GET", path, None).await.1["step"], "settings");
    assert_eq!(
        alice
            .call("POST", commit, Some(empty_settings.clone()))
            .await
            .0,
        StatusCode::NO_CONTENT
    );
    assert_eq!(alice.call("GET", path, None).await.1["step"], "restored");
    assert_eq!(
        alice
            .call("POST", commit, Some(empty_settings.clone()))
            .await
            .0,
        StatusCode::CONFLICT
    );
    assert_eq!(
        alice
            .call("POST", path, Some(json!({"action":"start_fresh"})))
            .await
            .0,
        StatusCode::CONFLICT
    );
    assert_eq!(
        alice
            .call("POST", path, Some(json!({"action":"finish"})))
            .await
            .1["step"],
        "complete"
    );

    bob.entry(None, "2026-03-01", "12", "expense").await;
    let first = bob.call("GET", path, None).await.1;
    assert_eq!(first["step"], "appearance");
    assert_eq!(first["can_restore"], false);
    bob.call("POST", path, Some(choose)).await;
    assert_eq!(
        bob.call("POST", commit, Some(empty_settings)).await.0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    bob.call("POST", path, Some(json!({"action":"start_fresh"})))
        .await;
    let setup = json!({"categories":["Existing groceries"],"labels":[]});
    assert_eq!(
        bob.call("POST", "/api/classification/setup", Some(setup))
            .await
            .0,
        StatusCode::NO_CONTENT
    );
    let stale = json!({"action":"apply_starters", "categories":["Transport"], "labels":[]});
    assert_eq!(
        bob.call("POST", path, Some(stale)).await.0,
        StatusCode::CONFLICT
    );
    assert_eq!(
        bob.call("POST", path, Some(json!({"action":"finish"})))
            .await
            .1["step"],
        "complete"
    );
    let categories = bob.call("GET", "/api/classification", None).await.1;
    assert_eq!(categories["categories"].as_array().unwrap().len(), 1);
    assert_eq!(categories["categories"][0]["name"], "Existing groceries");
}

#[tokio::test]
async fn sessions_rotate_persist_and_require_csrf() {
    let h = Harness::new().await;
    let mut anonymous = Client {
        app: h.app.clone(),
        cookie: None,
        csrf: None,
    };
    for path in ["/api/sources", "/api/transactions", "/api/summary"] {
        assert_eq!(
            anonymous.call("GET", path, None).await.0,
            StatusCode::UNAUTHORIZED
        );
    }
    anonymous.call("GET", "/api/session", None).await;
    let old_cookie = anonymous.cookie.clone();
    let login = json!({ "username": "alice", "password": PASSWORD });
    assert_eq!(
        anonymous
            .send("POST", "/api/login", Some(login.clone()), false, ORIGIN)
            .await
            .0,
        StatusCode::FORBIDDEN
    );
    let (status, wrong_origin) = anonymous
        .send(
            "POST",
            "/api/login",
            Some(login.clone()),
            true,
            "https://elsewhere.test",
        )
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(
        wrong_origin["error"],
        format!(
            "This address does not match the configured app address. Open {ORIGIN} and try again."
        )
    );
    let (status, missing_csrf) = anonymous
        .send("POST", "/api/login", Some(login.clone()), false, ORIGIN)
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(
        missing_csrf["error"],
        "Your session changed. Refresh the page and try again."
    );
    assert_eq!(
        anonymous
            .call(
                "POST",
                "/api/login",
                Some(json!({ "username": "alice", "password": "wrong" }))
            )
            .await
            .0,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        anonymous.call("POST", "/api/login", Some(login)).await.0,
        StatusCode::OK
    );
    assert_ne!(old_cookie, anonymous.cookie);
    let mut stale = Client {
        app: h.app.clone(),
        cookie: old_cookie,
        csrf: None,
    };
    assert!(stale.call("GET", "/api/session", None).await.1["user"].is_null());
    // A new connection and router use the on-disk session, not process memory.
    let reopened = db::connect(h._directory.path()).await.unwrap();
    anonymous.app = coinz::app(reopened, config()).await.unwrap();
    assert_eq!(
        anonymous.call("GET", "/api/session", None).await.1["user"]["username"],
        "alice"
    );
    let logged_in_cookie = anonymous.cookie.clone();
    assert_eq!(
        anonymous.call("POST", "/api/logout", None).await.0,
        StatusCode::NO_CONTENT
    );
    anonymous.cookie = logged_in_cookie;
    assert_eq!(
        anonymous.call("GET", "/api/sources", None).await.0,
        StatusCode::UNAUTHORIZED
    );
}

#[tokio::test]
async fn manual_tracking_works_without_sources_balances_or_opening_dates() {
    let h = Harness::new().await;
    let mut alice = h.client("alice").await;
    assert_eq!(alice.call("GET", "/api/sources", None).await.1, json!([]));
    // Omitted and explicit-null source are both supported.
    let mut income = entry(None, "2026-11-02", "2000", "income");
    income.as_object_mut().unwrap().remove("source_id");
    assert_eq!(
        alice
            .call("POST", "/api/transactions", Some(income))
            .await
            .0,
        StatusCode::CREATED
    );
    let expense = alice.entry(None, "2026-11-03", "12,34", "expense").await;
    alice.entry(None, "2026-12-01", "999", "income").await;
    alice.entry(None, "2020-01-01", "10", "expense").await;
    let summary = alice
        .call("GET", "/api/summary?month=2026-11", None)
        .await
        .1;
    assert_eq!(summary["income_cents"], "200000");
    assert_eq!(summary["spending_cents"], "1234");
    assert_eq!(summary["net_cents"], "198766");
    assert_eq!(summary["transaction_count"], 2);
    let rows = alice
        .call("GET", "/api/transactions?month=2026-11", None)
        .await
        .1;
    assert!(rows[0]["source_id"].is_null());
    assert!(rows[0]["source_name"].is_null());
    assert_eq!(
        alice
            .call(
                "PUT",
                &format!("/api/transactions/{expense}"),
                Some(entry(None, "2026-11-03", "13.34", "expense"))
            )
            .await
            .0,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        alice
            .call("GET", "/api/summary?month=2026-11", None)
            .await
            .1["spending_cents"],
        "1334"
    );
    assert_eq!(
        alice
            .call("DELETE", &format!("/api/transactions/{expense}"), None)
            .await
            .0,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        alice
            .call("GET", "/api/summary?month=2026-11", None)
            .await
            .1["spending_cents"],
        "0"
    );
}

#[tokio::test]
async fn source_metadata_filters_entries_and_can_be_attached_or_removed() {
    let h = Harness::new().await;
    let mut alice = h.client("alice").await;
    let source = alice.source("N26").await;
    let manual = alice.entry(None, "2026-11-01", "20", "expense").await;
    alice
        .entry(Some(&source), "2026-11-01", "10", "expense")
        .await;
    let path = format!("/api/summary?month=2026-11&source_id={source}");
    assert_eq!(
        alice.call("GET", &path, None).await.1["spending_cents"],
        "1000"
    );
    assert_eq!(
        alice
            .call("GET", "/api/summary?month=2026-11", None)
            .await
            .1["spending_cents"],
        "3000"
    );
    assert_eq!(
        alice
            .call(
                "PUT",
                &format!("/api/transactions/{manual}"),
                Some(entry(Some(&source), "2026-11-01", "20", "expense"))
            )
            .await
            .0,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        alice.call("GET", &path, None).await.1["spending_cents"],
        "3000"
    );
    assert_eq!(
        alice
            .call(
                "PUT",
                &format!("/api/transactions/{manual}"),
                Some(entry(None, "2026-11-01", "20", "expense"))
            )
            .await
            .0,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        alice.call("GET", &path, None).await.1["spending_cents"],
        "1000"
    );
    let rows = alice
        .call(
            "GET",
            &format!("/api/transactions?month=2026-11&source_id={source}"),
            None,
        )
        .await
        .1;
    assert_eq!(rows[0]["source_name"], "N26");
    assert_eq!(rows.as_array().unwrap().len(), 1);
    let sources = alice.call("GET", "/api/sources", None).await.1;
    assert!(sources[0].get("balance_cents").is_none());
}

#[tokio::test]
async fn sources_and_sourceless_entries_are_isolated_between_users() {
    let h = Harness::new().await;
    let mut alice = h.client("alice").await;
    let mut bob = h.client("bob").await;
    let source = alice.source("N26").await;
    let transaction = alice.entry(None, "2026-11-02", "10", "expense").await;
    let bob_source = bob.source("Erste").await;
    assert_eq!(
        bob.call("GET", "/api/transactions?month=2026-11", None)
            .await
            .1,
        json!([])
    );
    assert_eq!(
        bob.call("GET", "/api/summary?month=2026-11", None).await.1["transaction_count"],
        0
    );
    for path in [
        format!("/api/summary?month=2026-11&source_id={source}"),
        format!("/api/transactions?month=2026-11&source_id={source}"),
    ] {
        assert_eq!(bob.call("GET", &path, None).await.0, StatusCode::NOT_FOUND);
    }
    assert_eq!(
        bob.call(
            "POST",
            "/api/transactions",
            Some(entry(Some(&source), "2026-11-02", "99", "expense"))
        )
        .await
        .0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        bob.call(
            "PUT",
            &format!("/api/transactions/{transaction}"),
            Some(entry(Some(&bob_source), "2026-11-02", "99", "income"))
        )
        .await
        .0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        bob.call("DELETE", &format!("/api/transactions/{transaction}"), None)
            .await
            .0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        alice
            .call("GET", "/api/summary?month=2026-11", None)
            .await
            .1["spending_cents"],
        "1000"
    );
}

#[tokio::test]
async fn invalid_inputs_and_retired_balance_routes_do_not_mutate_data() {
    let h = Harness::new().await;
    let mut alice = h.client("alice").await;
    for body in [
        entry(None, "2026-11-02", "0", "expense"),
        entry(None, "2026-11-02", "-1", "expense"),
        entry(None, "2026-11-02", "12.345", "income"),
        entry(None, "2026-11-31", "1", "expense"),
        entry(None, "2026-11-01", "92233720368547758.08", "income"),
    ] {
        assert_eq!(
            alice.call("POST", "/api/transactions", Some(body)).await.0,
            StatusCode::UNPROCESSABLE_ENTITY
        );
    }
    for (method, path, body) in [
        ("GET", "/api/accounts", None),
        ("POST", "/api/accounts", Some(json!({"name":"Retired"}))),
        ("GET", "/api/accounts/anything/snapshots", None),
        (
            "POST",
            "/api/accounts/anything/snapshots",
            Some(json!({"as_of_date":"2026-11-01","balance":"100"})),
        ),
        ("DELETE", "/api/accounts/anything/snapshots/anything", None),
    ] {
        assert_eq!(
            alice.call(method, path, body).await.0,
            StatusCode::NOT_FOUND
        );
    }
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM transactions")
            .fetch_one(&h.pool)
            .await
            .unwrap(),
        0
    );
}

const SMALL_IMPORT_CSV: &str = include_str!("fixtures/import-regression.csv");
const SMALL_OVERLAP_CSV: &str = include_str!("fixtures/import-regression-overlap.csv");

#[tokio::test]
async fn expanded_demo_imports_rules_reports_repeats_and_overlap() {
    let h = Harness::new().await;
    let mut alice = h.client("alice").await;
    let mut bob = h.client("bob").await;
    let source = alice.source("Expanded synthetic demo").await;
    let food = classification_item(&mut alice, "category", "Eating out").await;
    let optional = classification_item(&mut alice, "label", "Discretionary").await;
    label_rule(&mut alice, "Coffee demo", &food, &[&optional], None).await;
    let demo = include_str!("../../examples/imports/demo.csv");
    let overlap = include_str!("../../examples/imports/demo-overlap.csv");
    let mut input = import_input(&source, demo, json!([]));
    let (status, preview) = alice
        .call("POST", "/api/imports/preview", Some(input.clone()))
        .await;
    assert_eq!(status, StatusCode::OK, "{preview}");
    assert_eq!(preview["rows"].as_array().unwrap().len(), 106);
    assert!(
        preview["rows"]
            .as_array()
            .unwrap()
            .iter()
            .all(|r| r["status"] == "new")
    );
    let (status, without_ids) = alice
        .call(
            "POST",
            "/api/imports/preview",
            Some(json!({
                "source_id": source,
                "csv": demo,
                "layout": {
                    "date": "date", "description": "description", "amount": "amount",
                    "delimiter": ",", "date_format": "YYYY-MM-DD", "decimal": ".", "grouping": ""
                }
            })),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{without_ids}");
    let reviews: Vec<_> = without_ids["rows"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|row| row["status"] == "review")
        .collect();
    assert_eq!(reviews.len(), 3);
    for (row, other_record) in reviews.into_iter().zip([12, 49, 83]) {
        assert!(row["description"].as_str().unwrap().ends_with("Flat white"));
        assert_eq!(
            row["duplicate_reasons"],
            json!([{"kind": "same_file_fields", "other_record": other_record}])
        );
    }
    input["rules_revision"] = preview["rules_revision"].clone();
    let (status, committed) = alice
        .call("POST", "/api/imports/commit", Some(input.clone()))
        .await;
    assert_eq!(status, StatusCode::OK, "{committed}");
    assert_eq!(committed["added"], 106);
    for (month, count, income, spending) in [
        ("2026-09", 37, "240000", "191433"),
        ("2026-10", 34, "240000", "170448"),
        ("2026-11", 35, "258500", "159688"),
    ] {
        let (status, report) = alice
            .call("GET", &format!("/api/dashboard?month={month}"), None)
            .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(report["monthly"]["transaction_count"], count);
        assert_eq!(report["monthly"]["income_cents"], income);
        assert_eq!(report["monthly"]["spending_cents"], spending);
        let coffee = report["spending_categories"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["category"]["id"] == food)
            .unwrap();
        assert_eq!(coffee["entry_count"], 3);
        assert_eq!(coffee["spending_cents"], "1380");
    }
    let coffees = alice
        .call(
            "GET",
            "/api/entries?start=2026-11-07&end=2026-11-07&q=Flat%20white",
            None,
        )
        .await
        .1;
    assert_eq!(coffees["totals"]["transaction_count"], 2);
    assert_eq!(coffees["totals"]["spending_cents"], "760");
    assert!(
        coffees["entries"]
            .as_array()
            .unwrap()
            .iter()
            .all(|r| r["labels"][0]["id"] == optional)
    );
    assert_eq!(
        alice
            .call("POST", "/api/imports/commit", Some(input))
            .await
            .1["known"],
        106
    );
    let result = import_ok(&mut alice, &source, overlap, json!([])).await;
    assert_eq!(result["added"], 1);
    assert_eq!(result["known"], 3);
    assert_eq!(
        alice
            .call("GET", "/api/dashboard?month=2026-11", None)
            .await
            .1["monthly"]["spending_cents"],
        "161288"
    );
    assert_eq!(
        bob.call("GET", "/api/dashboard?month=2026-11", None)
            .await
            .1["spending_categories"],
        json!([])
    );
}

fn import_input(source: &str, csv: &str, decisions: Value) -> Value {
    json!({"source_id":source,"csv":csv,"decisions":decisions})
}

async fn import_ok(client: &mut Client, source: &str, csv: &str, decisions: Value) -> Value {
    let (status, result) = client
        .call(
            "POST",
            "/api/imports/commit",
            Some(import_input(source, csv, decisions)),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{result}");
    result
}

#[tokio::test]
async fn imports_preview_repeat_overlap_and_preserve_edits_and_deletions() {
    let h = Harness::new().await;
    let mut alice = h.client("alice").await;
    let source = alice.source("Example import stream").await;
    let (status, preview) = alice
        .call(
            "POST",
            "/api/imports/preview",
            Some(import_input(&source, SMALL_IMPORT_CSV, json!([]))),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{preview}");
    assert_eq!(preview["rows"].as_array().unwrap().len(), 16);
    assert!(
        preview["rows"]
            .as_array()
            .unwrap()
            .iter()
            .all(|r| r["status"] == "new")
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM transactions")
            .fetch_one(&h.pool)
            .await
            .unwrap(),
        0
    );
    assert_eq!(
        import_ok(&mut alice, &source, SMALL_IMPORT_CSV, json!([])).await["added"],
        16
    );
    for (month, spending, net) in [
        ("2026-10", "96024", "143976"),
        ("2026-11", "106379", "133621"),
    ] {
        let summary = alice
            .call("GET", &format!("/api/summary?month={month}"), None)
            .await
            .1;
        assert_eq!(summary["income_cents"], "240000");
        assert_eq!(summary["spending_cents"], spending);
        assert_eq!(summary["net_cents"], net);
        assert_eq!(summary["transaction_count"], 8);
    }
    let repeated = import_ok(&mut alice, &source, SMALL_IMPORT_CSV, json!([])).await;
    assert_eq!(repeated["added"], 0);
    assert_eq!(repeated["known"], 16);
    let overlap = import_ok(&mut alice, &source, SMALL_OVERLAP_CSV, json!([])).await;
    assert_eq!(overlap["added"], 1);
    assert_eq!(overlap["known"], 3);
    let summary = alice
        .call("GET", "/api/summary?month=2026-11", None)
        .await
        .1;
    assert_eq!(summary["spending_cents"], "107979");
    assert_eq!(summary["net_cents"], "132021");
    // Edits retain provenance; deletion releases the bank row for reimport.
    let rows = alice
        .call("GET", "/api/transactions?month=2026-11", None)
        .await
        .1;
    let edited = rows
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["description"] == "Example cinema")
        .unwrap();
    let edited_id = edited["id"].as_str().unwrap();
    assert_eq!(alice.call("PUT", &format!("/api/transactions/{edited_id}"), Some(json!({"source_id":null,"date":"2026-11-29","description":"My edited note","amount":"18","kind":"expense"}))).await.0, StatusCode::NO_CONTENT);
    let deleted = rows
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["description"] == "Example restaurant")
        .unwrap()["id"]
        .as_str()
        .unwrap();
    assert_eq!(
        alice
            .call("DELETE", &format!("/api/transactions/{deleted}"), None)
            .await
            .0,
        StatusCode::NO_CONTENT
    );
    let changed_file = format!("{}\n", SMALL_OVERLAP_CSV.replace('\n', "\r\n"));
    let result = import_ok(&mut alice, &source, &changed_file, json!([])).await;
    assert_eq!(result["added"], 1);
    assert_eq!(result["known"], 3);
    assert_eq!(
        alice
            .call("GET", "/api/transactions?month=2026-11", None)
            .await
            .1
            .as_array()
            .unwrap()
            .iter()
            .filter(|r| r["description"] == "My edited note")
            .count(),
        1
    );
}

#[tokio::test]
async fn import_review_matching_conflicts_and_invalid_rows_are_atomic() {
    let h = Harness::new().await;
    let mut alice = h.client("alice").await;
    let source = alice.source("Review example").await;
    let manual = alice.entry(None, "2026-11-01", "3.50", "expense").await;
    let csv = "date,description,amount,external_id\n2026-11-01,Synthetic entry,-3.50,\n";
    let input = import_input(&source, csv, json!([]));
    let preview = alice
        .call("POST", "/api/imports/preview", Some(input.clone()))
        .await
        .1;
    assert_eq!(preview["rows"][0]["status"], "review");
    assert_eq!(preview["rows"][0]["candidates"][0]["id"], manual);
    assert_eq!(
        preview["rows"][0]["duplicate_reasons"],
        json!([{"kind":"recorded_entry"}])
    );
    let pair = format!("{csv}2026-11-01,Synthetic entry,-3.50,\n");
    let (status, preview) = alice
        .call(
            "POST",
            "/api/imports/preview",
            Some(import_input(&source, &pair, json!([]))),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        preview["rows"][1]["duplicate_reasons"],
        json!([{"kind":"same_file_fields","other_record":2},{"kind":"recorded_entry"}])
    );
    assert_eq!(
        alice
            .call("POST", "/api/imports/commit", Some(input))
            .await
            .0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    let matched = import_ok(
        &mut alice,
        &source,
        csv,
        json!([{"record":2,"action":"match","transaction_id":manual}]),
    )
    .await;
    assert_eq!(matched["matched"], 1);
    let rows = alice
        .call("GET", "/api/transactions?month=2026-11", None)
        .await
        .1;
    assert_eq!(rows.as_array().unwrap().len(), 1);
    assert!(rows[0]["source_id"].is_null());
    assert_eq!(
        import_ok(&mut alice, &source, csv, json!([])).await["known"],
        1
    );
    // An overlapping ID-less export requires a decision, even after editing the entry.
    let moved_source = alice.source("Reassigned source").await;
    assert_eq!(alice.call("PUT", &format!("/api/transactions/{manual}"), Some(json!({
        "source_id":moved_source,"date":"2026-11-03","description":"Edited after import","amount":"4.50","kind":"expense"
    }))).await.0, StatusCode::NO_CONTENT);
    let overlap = format!("{csv}2026-11-02,New expense,-2.00,stable-new\n");
    let preview = alice
        .call(
            "POST",
            "/api/imports/preview",
            Some(import_input(&source, &overlap, json!([]))),
        )
        .await
        .1;
    assert_eq!(preview["rows"][0]["status"], "review");
    assert_eq!(preview["rows"][0]["candidates"][0]["id"], manual);
    assert_eq!(
        import_ok(
            &mut alice,
            &source,
            &overlap,
            json!([{"record":2,"action":"keep"}])
        )
        .await["added"],
        2
    );
    let conflict = "date,description,amount,external_id\n2026-11-03,First row,-1.00,first\n2026-11-02,New expense,-3.00,stable-new\n";
    let (status, preview) = alice
        .call(
            "POST",
            "/api/imports/preview",
            Some(import_input(&source, conflict, json!([]))),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(preview["rows"][1]["status"], "conflict");
    assert_eq!(
        preview["rows"][1]["duplicate_reasons"],
        json!([{"kind":"recorded_id_conflict"}])
    );
    assert_eq!(
        alice
            .call(
                "POST",
                "/api/imports/commit",
                Some(import_input(&source, conflict, json!([])))
            )
            .await
            .0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM transactions WHERE description='First row'"
        )
        .fetch_one(&h.pool)
        .await
        .unwrap(),
        0
    );
    assert_eq!(
        import_ok(
            &mut alice,
            &source,
            conflict,
            json!([{"record":3,"action":"skip"}])
        )
        .await["skipped"],
        1
    );
    let invalid = "date,description,amount,external_id\n2026-11-03,Must roll back,-2.00,rollback\n2026-02-30,Bad,2.999,bad\n";
    assert_eq!(
        alice
            .call(
                "POST",
                "/api/imports/commit",
                Some(import_input(&source, invalid, json!([])))
            )
            .await
            .0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM transactions WHERE description='Must roll back'"
        )
        .fetch_one(&h.pool)
        .await
        .unwrap(),
        0
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM import_records WHERE external_id='rollback'"
        )
        .fetch_one(&h.pool)
        .await
        .unwrap(),
        0
    );
    // Repeated external IDs within one file cannot silently merge.
    let repeated_ids =
        "date,description,amount,external_id\n2026-11-03,One,-1,repeat\n2026-11-03,Two,-2,repeat\n";
    let preview = alice
        .call(
            "POST",
            "/api/imports/preview",
            Some(import_input(&source, repeated_ids, json!([]))),
        )
        .await
        .1;
    assert_eq!(preview["rows"][1]["status"], "conflict");
    let repeated_reason = json!([{"kind":"same_file_id","other_record":2}]);
    assert_eq!(preview["rows"][1]["duplicate_reasons"], repeated_reason);
    let (status, without_source) = alice
        .call(
            "POST",
            "/api/imports/preview",
            Some(json!({"csv":repeated_ids})),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(without_source["rows"][1]["status"], "review");
    assert_eq!(
        without_source["rows"][1]["duplicate_reasons"],
        repeated_reason
    );
    assert_eq!(
        import_ok(
            &mut alice,
            &source,
            repeated_ids,
            json!([{"record":3,"action":"skip"}])
        )
        .await["added"],
        1
    );
}

#[tokio::test]
async fn imports_enforce_source_match_ownership_csrf_limits_and_concurrent_idempotence() {
    let h = Harness::new().await;
    let mut alice = h.client("alice").await;
    let mut bob = h.client("bob").await;
    let source = alice.source("Private synthetic stream").await;
    let bob_source = bob.source("Bob stream").await;
    for endpoint in ["preview", "commit"] {
        let path = format!("/api/imports/{endpoint}");
        assert_eq!(
            bob.call(
                "POST",
                &path,
                Some(import_input(&source, SMALL_IMPORT_CSV, json!([])))
            )
            .await
            .0,
            StatusCode::NOT_FOUND
        );
        assert_eq!(
            alice
                .send(
                    "POST",
                    &path,
                    Some(import_input(&source, SMALL_IMPORT_CSV, json!([]))),
                    false,
                    ORIGIN
                )
                .await
                .0,
            StatusCode::FORBIDDEN
        );
    }
    let foreign = bob.entry(None, "2026-11-01", "3.50", "expense").await;
    let csv = "date,description,amount,external_id\n2026-11-01,Synthetic entry,-3.50,match\n";
    assert_eq!(
        alice
            .call(
                "POST",
                "/api/imports/commit",
                Some(import_input(
                    &source,
                    csv,
                    json!([{"record":2,"action":"match","transaction_id":foreign}])
                ))
            )
            .await
            .0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM import_records")
            .fetch_one(&h.pool)
            .await
            .unwrap(),
        0
    );
    let mut parallel = alice.clone();
    let a = import_input(&source, SMALL_IMPORT_CSV, json!([]));
    let b = a.clone();
    let (first, second) = tokio::join!(
        alice.call("POST", "/api/imports/commit", Some(a)),
        parallel.call("POST", "/api/imports/commit", Some(b))
    );
    assert_eq!(first.0, StatusCode::OK, "{}", first.1);
    assert_eq!(second.0, StatusCode::OK, "{}", second.1);
    assert_eq!(
        first.1["added"].as_u64().unwrap() + second.1["added"].as_u64().unwrap(),
        16
    );
    let bob_preview = bob
        .call(
            "POST",
            "/api/imports/preview",
            Some(import_input(&bob_source, SMALL_IMPORT_CSV, json!([]))),
        )
        .await
        .1;
    assert!(
        bob_preview["rows"]
            .as_array()
            .unwrap()
            .iter()
            .all(|r| r["status"] == "new")
    );
    let another_source = alice.source("Separate stream").await;
    assert_eq!(
        import_ok(&mut alice, &another_source, SMALL_IMPORT_CSV, json!([])).await["added"],
        16
    );
    // Valid JSON larger than the ledger's 16 KiB limit reaches the importer.
    let many_rows = format!(
        "date,description,amount,external_id\n{}",
        (0..600)
            .map(|i| format!("2026-11-01,Example purchase {i},-1,id-{i}\n"))
            .collect::<String>()
    );
    assert_eq!(
        alice
            .call(
                "POST",
                "/api/imports/preview",
                Some(import_input(&source, &many_rows, json!([])))
            )
            .await
            .0,
        StatusCode::OK
    );
    let oversized = "x".repeat(256 * 1024 + 1);
    assert_eq!(
        alice
            .call(
                "POST",
                "/api/imports/preview",
                Some(import_input(&source, &oversized, json!([])))
            )
            .await
            .0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
}

#[tokio::test]
async fn mixed_id_imports_review_missing_ids_regardless_of_row_order() {
    let h = Harness::new().await;
    let mut alice = h.client("alice").await;
    for ids in [
        vec!["", "bank-1"],
        vec!["bank-1", ""],
        vec!["", "bank-1", "bank-2"],
        vec!["bank-2", "", "bank-1"],
    ] {
        let source = alice.source("Mixed-ID synthetic stream").await;
        let csv = format!(
            "date,description,amount,external_id\n{}",
            ids.iter()
                .map(|id| format!("2026-11-01,Mixed-ID coffee,-3.50,{id}\n"))
                .collect::<String>()
        );
        let (status, preview) = alice
            .call(
                "POST",
                "/api/imports/preview",
                Some(import_input(&source, &csv, json!([]))),
            )
            .await;
        assert_eq!(status, StatusCode::OK, "{preview}");
        for (row, id) in preview["rows"].as_array().unwrap().iter().zip(&ids) {
            assert_eq!(
                row["status"],
                if id.is_empty() { "review" } else { "new" },
                "unexpected classification for {ids:?}: {preview}"
            );
        }
        assert_eq!(
            alice
                .call(
                    "POST",
                    "/api/imports/commit",
                    Some(import_input(&source, &csv, json!([]))),
                )
                .await
                .0,
            StatusCode::UNPROCESSABLE_ENTITY
        );
        for table in ["transactions", "import_records"] {
            assert_eq!(
                sqlx::query_scalar::<_, i64>(&format!(
                    "SELECT count(*) FROM {table} WHERE source_id=?"
                ))
                .bind(&source)
                .fetch_one(&h.pool)
                .await
                .unwrap(),
                0,
                "failed import must leave no {table}"
            );
        }
        // Distinct stable IDs remain eligible even alongside an ambiguous ID-less row.
        let stable_records: Vec<usize> = ids
            .iter()
            .enumerate()
            .filter(|(_, id)| !id.is_empty())
            .map(|(index, _)| index + 2)
            .collect();
        let (status, result) = alice
            .call(
                "POST",
                "/api/imports/commit",
                Some(json!({"source_id":source,"csv":csv,"selected_records":stable_records})),
            )
            .await;
        assert_eq!(status, StatusCode::OK, "{result}");
        assert_eq!(result["added"], ids.len() - 1);
        assert_eq!(result["excluded"], 1);

        let blank_record = ids.iter().position(|id| id.is_empty()).unwrap() + 2;
        let kept = import_ok(
            &mut alice,
            &source,
            &csv,
            json!([{"record":blank_record,"action":"keep"}]),
        )
        .await;
        assert_eq!(kept["added"], 1);
        assert_eq!(kept["known"], ids.len() - 1);
        let repeated = import_ok(&mut alice, &source, &csv, json!([])).await;
        assert_eq!(repeated["added"], 0);
        assert_eq!(repeated["known"], ids.len());
    }
}

#[tokio::test]
async fn idless_imports_review_identical_rows_and_allow_deleted_rows_again() {
    let h = Harness::new().await;
    let mut alice = h.client("alice").await;
    let source = alice.source("ID-less synthetic stream").await;
    let one = "date,description,amount,external_id\n2026-11-01,ID-less coffee,-3.50,\n";
    let three =
        format!("{one}2026-11-01,ID-less coffee,-3.50,\n2026-11-02,ID-less coffee,-3.50,\n");
    let preview = alice
        .call(
            "POST",
            "/api/imports/preview",
            Some(import_input(&source, &three, json!([]))),
        )
        .await
        .1;
    assert_eq!(preview["rows"][0]["status"], "new");
    assert_eq!(preview["rows"][1]["status"], "review");
    assert_eq!(
        preview["rows"][1]["duplicate_reasons"],
        json!([{"kind":"same_file_fields","other_record":2}])
    );
    assert_eq!(preview["rows"][2]["status"], "new");
    assert_eq!(preview["rows"][2]["duplicate_reasons"], json!([]));
    assert_eq!(
        alice
            .call(
                "POST",
                "/api/imports/commit",
                Some(import_input(&source, &three, json!([])))
            )
            .await
            .0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM transactions")
            .fetch_one(&h.pool)
            .await
            .unwrap(),
        0
    );
    assert_eq!(
        import_ok(
            &mut alice,
            &source,
            &three,
            json!([{"record":3,"action":"keep"}])
        )
        .await["added"],
        3
    );
    let rows = alice
        .call("GET", "/api/transactions?month=2026-11", None)
        .await
        .1;
    for row in rows.as_array().unwrap() {
        assert_eq!(
            alice
                .call(
                    "DELETE",
                    &format!("/api/transactions/{}", row["id"].as_str().unwrap()),
                    None
                )
                .await
                .0,
            StatusCode::NO_CONTENT
        );
    }
    let preview = alice
        .call(
            "POST",
            "/api/imports/preview",
            Some(import_input(&source, one, json!([]))),
        )
        .await
        .1;
    assert_eq!(preview["rows"][0]["status"], "new");
    assert_eq!(
        import_ok(&mut alice, &source, one, json!([])).await["added"],
        1
    );
}

#[tokio::test]
async fn selected_imports_leave_exclusions_available_and_recheck_selected_rows() {
    let h = Harness::new().await;
    let mut alice = h.client("alice").await;
    let source = alice.source("Selected synthetic stream").await;
    let csv = "date,description,amount,external_id\n2026-11-01,One,-1.25,one\n2026-11-02,Two,-2.50,two\n2026-02-30,Invalid,1.234,bad\n";
    let input = |records: Value| json!({"source_id":source,"csv":csv,"selected_records":records,"decisions":[]});
    let (status, first) = alice
        .call("POST", "/api/imports/commit", Some(input(json!([2]))))
        .await;
    assert_eq!(status, StatusCode::OK, "{first}");
    assert_eq!(first["added"], 1);
    assert_eq!(first["excluded"], 2);
    assert_eq!(first["spending_cents"], "125");
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM import_records")
            .fetch_one(&h.pool)
            .await
            .unwrap(),
        1
    );
    let second = alice
        .call("POST", "/api/imports/commit", Some(input(json!([3]))))
        .await;
    assert_eq!(second.0, StatusCode::OK, "{}", second.1);
    assert_eq!(second.1["added"], 1);
    assert_eq!(second.1["spending_cents"], "250");
    assert_eq!(second.1["known"], 1);
    assert_eq!(
        alice
            .call("POST", "/api/imports/commit", Some(input(json!([2, 3]))))
            .await
            .1["added"],
        0
    );
    for invalid in [json!([4]), json!([2, 2]), json!([999])] {
        assert_eq!(
            alice
                .call("POST", "/api/imports/commit", Some(input(invalid)))
                .await
                .0,
            StatusCode::UNPROCESSABLE_ENTITY
        );
    }
    let mut bad = input(json!([]));
    bad["decisions"] = json!([{"record":2,"action":"keep"}]);
    assert_eq!(
        alice.call("POST", "/api/imports/commit", Some(bad)).await.0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    let manual = alice.entry(None, "2026-11-03", "3", "expense").await;
    let ambiguous = "date,description,amount,external_id\n2026-11-03,Synthetic entry,-3,manual-match\n2026-11-04,Another,-4,new\n";
    let partial = json!({"source_id":source,"csv":ambiguous,"selected_records":[3],"decisions":[]});
    assert_eq!(
        alice
            .call("POST", "/api/imports/commit", Some(partial))
            .await
            .1["added"],
        1
    );
    let matched = json!({"source_id":source,"csv":ambiguous,"selected_records":[2],"decisions":[{"record":2,"action":"match","transaction_id":manual}]});
    assert_eq!(
        alice
            .call("POST", "/api/imports/commit", Some(matched))
            .await
            .1["matched"],
        1
    );
    let entries = alice
        .call("GET", "/api/transactions?month=2026-11", None)
        .await
        .1;
    let entry = entries
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["id"] == manual)
        .unwrap();
    assert_eq!(entry["origin"], "manual");
    assert_eq!(entry["csv_linked"], true);
    assert!(
        entries
            .as_array()
            .unwrap()
            .iter()
            .filter(|r| r["id"] != manual)
            .all(|r| r["origin"] == "csv")
    );
}

#[tokio::test]
async fn inline_fields_provenance_and_bulk_deletion_enforce_ownership_and_atomicity() {
    let h = Harness::new().await;
    let mut alice = h.client("alice").await;
    let mut bob = h.client("bob").await;
    let source = alice.source("Owned stream").await;
    let foreign_source = bob.source("Foreign stream").await;
    let manual = alice.entry(None, "2026-11-01", "1.25", "expense").await;
    let foreign = bob.entry(None, "2026-11-01", "2.50", "expense").await;
    let path = format!("/api/transactions/{manual}");
    for input in [
        json!({"field":"description","value":"Edited"}),
        json!({"field":"amount","value":"2.34","kind":"income"}),
        json!({"field":"date","value":"2026-11-02"}),
        json!({"field":"source","value":source}),
    ] {
        assert_eq!(
            alice.call("PATCH", &path, Some(input)).await.0,
            StatusCode::NO_CONTENT
        );
    }
    let row = alice
        .call("GET", "/api/transactions?month=2026-11", None)
        .await
        .1[0]
        .clone();
    assert_eq!(row["description"], "Edited");
    assert_eq!(row["amount_cents"], "234");
    assert_eq!(row["date"], "2026-11-02");
    assert_eq!(row["source_id"], source);
    assert_eq!(row["origin"], "manual");
    assert_eq!(row["csv_linked"], false);
    assert_eq!(
        bob.call(
            "PATCH",
            &path,
            Some(json!({"field":"description","value":"Forbidden"}))
        )
        .await
        .0,
        StatusCode::NOT_FOUND
    );
    for bad in [
        json!({"field":"source","value":foreign_source}),
        json!({"field":"amount","value":"1.234","kind":"expense"}),
        json!({"field":"date","value":"2026-02-30"}),
        json!({"field":"origin","value":"csv"}),
    ] {
        assert!(!alice.call("PATCH", &path, Some(bad)).await.0.is_success());
    }
    assert_eq!(
        alice
            .send(
                "PATCH",
                &path,
                Some(json!({"field":"description","value":"No CSRF"})),
                false,
                ORIGIN
            )
            .await
            .0,
        StatusCode::FORBIDDEN
    );
    import_ok(&mut alice, &source, SMALL_IMPORT_CSV, json!([])).await;
    let rows = alice
        .call("GET", "/api/transactions?month=2026-11", None)
        .await
        .1;
    let imported = rows
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["origin"] == "csv")
        .unwrap()["id"]
        .as_str()
        .unwrap();
    let evidence_path = format!("/api/transactions/{imported}/provenance");
    let evidence = alice.call("GET", &evidence_path, None).await;
    assert_eq!(evidence.0, StatusCode::OK);
    assert_eq!(evidence.1[0]["source_name"], "Owned stream");
    assert_eq!(
        bob.call("GET", &evidence_path, None).await.0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        alice
            .call(
                "POST",
                "/api/transactions/bulk-delete",
                Some(json!({"ids":[manual,foreign]}))
            )
            .await
            .0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        alice
            .call("GET", "/api/transactions?month=2026-11", None)
            .await
            .1
            .as_array()
            .unwrap()
            .len(),
        9
    );
    for ids in [json!([]), json!([manual, manual]), json!(["missing"])] {
        assert!(
            !alice
                .call(
                    "POST",
                    "/api/transactions/bulk-delete",
                    Some(json!({"ids":ids}))
                )
                .await
                .0
                .is_success()
        );
    }
    assert_eq!(
        alice
            .send(
                "POST",
                "/api/transactions/bulk-delete",
                Some(json!({"ids":[manual]})),
                false,
                ORIGIN
            )
            .await
            .0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        alice
            .call(
                "POST",
                "/api/transactions/bulk-delete",
                Some(json!({"ids":[manual,imported]}))
            )
            .await
            .0,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        import_ok(&mut alice, &source, SMALL_IMPORT_CSV, json!([])).await["added"],
        1
    );
    assert_eq!(
        bob.call("GET", "/api/transactions?month=2026-11", None)
            .await
            .1
            .as_array()
            .unwrap()
            .len(),
        1
    );
}

#[tokio::test]
async fn deleting_all_imported_entries_allows_full_reimport() {
    let h = Harness::new().await;
    let mut alice = h.client("alice").await;
    let source = alice.source("Synthetic reimport").await;
    import_ok(&mut alice, &source, SMALL_IMPORT_CSV, json!([])).await;
    let ids: Vec<String> = sqlx::query_scalar("SELECT id FROM transactions")
        .fetch_all(&h.pool)
        .await
        .unwrap();
    assert_eq!(
        alice
            .call(
                "POST",
                "/api/transactions/bulk-delete",
                Some(json!({"ids":ids}))
            )
            .await
            .0,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        import_ok(&mut alice, &source, SMALL_IMPORT_CSV, json!([])).await["added"],
        16
    );
}

#[tokio::test]
async fn workspace_pagination_totals_dates_search_and_dashboard_are_owned() {
    let h = Harness::new().await;
    let mut alice = h.client("alice").await;
    let mut bob = h.client("bob").await;
    let source = alice.source("Report fixture").await;
    import_ok(&mut alice, &source, SMALL_IMPORT_CSV, json!([])).await;
    bob.entry(None, "2026-11-01", "9999", "expense").await;
    let (status, first) = alice.call("GET", "/api/entries?page_size=5", None).await;
    assert_eq!(status, StatusCode::OK, "{first}");
    assert_eq!(first["entries"].as_array().unwrap().len(), 5);
    assert_eq!(first["pages"], 4);
    assert_eq!(first["totals"]["transaction_count"], 16);
    assert_eq!(first["totals"]["spending_cents"], "202403");
    let second = alice
        .call("GET", "/api/entries?page_size=5&page=2", None)
        .await
        .1;
    assert!(second["entries"].as_array().unwrap().iter().all(|r| {
        !first["entries"]
            .as_array()
            .unwrap()
            .iter()
            .any(|a| a["id"] == r["id"])
    }));
    let all = alice
        .call("GET", "/api/entries?page_size=100", None)
        .await
        .1;
    let mut ranked = all["entries"].as_array().unwrap().clone();
    ranked.sort_by_key(|row| {
        std::cmp::Reverse(
            row["amount_cents"]
                .as_str()
                .unwrap()
                .parse::<i64>()
                .unwrap()
                .unsigned_abs(),
        )
    });
    let (status, highest) = alice
        .call("GET", "/api/entries?page_size=5&sort=highest&page=2", None)
        .await;
    assert_eq!(status, StatusCode::OK, "{highest}");
    assert_eq!(highest["entries"].as_array().unwrap(), &ranked[5..10]);
    assert_eq!(highest["totals"], first["totals"]);
    let november = alice
        .call("GET", "/api/entries?start=2026-11-01&end=2026-11-30", None)
        .await
        .1;
    assert_eq!(november["totals"]["spending_cents"], "106379");
    let day = alice
        .call("GET", "/api/entries?start=2026-11-01&end=2026-11-01", None)
        .await
        .1;
    assert_eq!(day["totals"]["transaction_count"], 1);
    assert!(
        day["entries"]
            .as_array()
            .unwrap()
            .iter()
            .all(|r| r["date"] == "2026-11-01")
    );
    let coffee = alice.call("GET", "/api/entries?q=COFFEE", None).await.1;
    assert!(coffee["totals"]["transaction_count"].as_u64().unwrap() > 0);
    assert!(coffee["entries"].as_array().unwrap().iter().all(|r| {
        r["description"]
            .as_str()
            .unwrap()
            .to_lowercase()
            .contains("coffee")
    }));
    let dashboard = alice
        .call("GET", "/api/dashboard?month=2026-11", None)
        .await
        .1;
    assert_eq!(dashboard["monthly"]["spending_cents"], "106379");
    assert_eq!(dashboard["yearly"]["spending_cents"], "202403");
    assert_eq!(dashboard["months"].as_array().unwrap().len(), 12);
    assert_eq!(dashboard["latest"].as_array().unwrap().len(), 5);
    assert_eq!(
        bob.call("GET", "/api/entries", None).await.1["totals"]["transaction_count"],
        1
    );
    for path in [
        "/api/entries?start=2026-02-30",
        "/api/entries?start=2026-12-01&end=2026-01-01",
        "/api/entries?page=0",
        "/api/entries?page_size=101",
        "/api/dashboard?month=2026-13",
    ] {
        assert_eq!(
            alice.call("GET", path, None).await.0,
            StatusCode::UNPROCESSABLE_ENTITY,
            "{path}"
        );
    }
    assert_eq!(
        alice
            .call("GET", "/api/dashboard?month=9999-12", None)
            .await
            .0,
        StatusCode::OK
    );
}

#[tokio::test]
async fn import_history_removal_preserves_edits_matches_and_rechecks_overlaps() {
    let h = Harness::new().await;
    let mut alice = h.client("alice").await;
    let mut bob = h.client("bob").await;
    let source = alice.source("Batch fixture").await;
    let manual = alice.entry(None, "2026-11-01", "3.50", "expense").await;
    let csv = "date,description,amount,external_id\n2026-11-01,Synthetic entry,-3.50,manual\n2026-10-01,Unchanged,-1,one\n2026-11-02,Edited,-2,two\n2026-11-03,Shared,-3,three\n2026-11-04,Deleted,-4,four\n";
    let input = json!({"source_id":source,"csv":csv,"filename":"/fake/path/batch.csv","decisions":[{"record":2,"action":"match","transaction_id":manual}]});
    assert_eq!(
        alice
            .call("POST", "/api/imports/commit", Some(input))
            .await
            .0,
        StatusCode::OK
    );
    let list = alice.call("GET", "/api/imports/history", None).await.1;
    let batch = &list["batches"][0];
    assert_eq!(batch["filename"], "batch.csv");
    assert_eq!(batch["added"], 4);
    assert_eq!(batch["matched"], 1);
    let id = batch["id"].as_str().unwrap();
    let path = format!("/api/imports/history/{id}");
    let removal = format!("{path}/remove");
    assert_eq!(bob.call("GET", &path, None).await.0, StatusCode::NOT_FOUND);
    assert_eq!(
        bob.call("GET", "/api/imports/history", None).await.1["batches"],
        json!([])
    );
    assert_eq!(
        bob.call("POST", &removal, Some(json!({"token":"no"})))
            .await
            .0,
        StatusCode::NOT_FOUND
    );
    let original = alice.call("GET", &path, None).await.1;
    assert_eq!(original["removable"], 4);
    let ids:Vec<(String,String)>=sqlx::query_as("SELECT id,description FROM transactions WHERE user_id=(SELECT id FROM users WHERE username='alice')").fetch_all(&h.pool).await.unwrap();
    let edited = &ids.iter().find(|(_, desc)| desc == "Edited").unwrap().0;
    let deleted = &ids.iter().find(|(_, desc)| desc == "Deleted").unwrap().0;
    alice
        .call(
            "PATCH",
            &format!("/api/transactions/{edited}"),
            Some(json!({"field":"description","value":"User revision"})),
        )
        .await;
    alice
        .call("DELETE", &format!("/api/transactions/{deleted}"), None)
        .await;
    let overlap = "date,description,amount,external_id\n2026-11-03,Shared,-3,three\n";
    import_ok(&mut alice, &source, overlap, json!([])).await;
    assert_eq!(
        alice
            .call("POST", &removal, Some(json!({"token":original["token"]})))
            .await
            .0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    let current = alice.call("GET", &path, None).await.1;
    assert_eq!(current["removable_entries"].as_array().unwrap().len(), 2);
    assert_eq!(current["edited_entries"][0]["description"], "User revision");
    assert_eq!(current["edited_entries"][0]["id"], *edited);
    assert!(
        current["removable_entries"]
            .as_array()
            .unwrap()
            .iter()
            .any(|entry| entry["description"] == "Shared" && entry["overlapping"] == true)
    );
    assert_eq!(current["removable"], 2);
    assert_eq!(current["edited"], 1);
    assert_eq!(current["overlapping"], 1);
    assert_eq!(current["already_deleted"], 1);
    assert_eq!(
        alice
            .send(
                "POST",
                &removal,
                Some(json!({"token":current["token"]})),
                false,
                ORIGIN
            )
            .await
            .0,
        StatusCode::FORBIDDEN
    );
    let result = alice
        .call("POST", &removal, Some(json!({"token":current["token"]})))
        .await;
    assert_eq!(result.0, StatusCode::OK, "{}", result.1);
    assert_eq!(result.1["removed"], 2);
    let current = alice.call("GET", &path, None).await.1;
    assert_eq!(current["removable"], 0);
    assert_eq!(current["batch"]["removed"], 2);
    assert_eq!(
        alice
            .call(
                "POST",
                &removal,
                Some(json!({"token":current["token"],"selected_edited_ids":[edited]}))
            )
            .await
            .1["removed"],
        1
    );
    let remaining = alice.call("GET", "/api/entries", None).await.1;
    assert_eq!(remaining["totals"]["transaction_count"], 1);
    assert!(
        remaining["entries"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["id"] == manual)
    );
    let preview = alice
        .call(
            "POST",
            "/api/imports/preview",
            Some(import_input(&source, csv, json!([]))),
        )
        .await
        .1;
    assert_eq!(preview["rows"][1]["status"], "new");
    assert_eq!(preview["rows"][2]["status"], "new");
    assert_eq!(preview["rows"][3]["status"], "new");
}

#[tokio::test]
async fn history_records_are_atomic_and_idless_repeats_preserve_creator_and_edits() {
    let h = Harness::new().await;
    let mut alice = h.client("alice").await;
    let source = alice.source("History regression").await;
    let csv = "date,description,amount,external_id\n2026-11-01,ID-less purchase,-1.25,\n";
    import_ok(&mut alice, &source, csv, json!([])).await;
    let batch = alice.call("GET", "/api/imports/history", None).await.1["batches"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let id = alice.call("GET", "/api/entries", None).await.1["entries"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let path = format!("/api/imports/history/{batch}");
    let token = alice.call("GET", &path, None).await.1["token"].clone();
    // Identical saves are not edits; changing and reverting still is an edit.
    alice
        .call(
            "PATCH",
            &format!("/api/transactions/{id}"),
            Some(json!({"field":"description","value":"ID-less purchase"})),
        )
        .await;
    assert_eq!(alice.call("GET", &path, None).await.1["token"], token);
    for description in ["Changed", "ID-less purchase"] {
        alice
            .call(
                "PATCH",
                &format!("/api/transactions/{id}"),
                Some(json!({"field":"description","value":description})),
            )
            .await;
    }
    assert_eq!(alice.call("GET", &path, None).await.1["edited"], 1);
    import_ok(&mut alice, &source, csv, json!([])).await;
    let review = alice.call("GET", &path, None).await.1;
    assert_eq!(review["overlapping"], 1);
    assert_eq!(review["edited"], 1);
    assert_eq!(
        alice
            .call(
                "POST",
                &format!("{path}/remove"),
                Some(json!({"token":review["token"]}))
            )
            .await
            .1["removed"],
        0
    );
    let invalid = "date,description,amount,external_id\n2026-11-02,Valid before failure,-2,ok\n2026-02-30,Invalid,-3,bad\n";
    assert_eq!(
        alice
            .call(
                "POST",
                "/api/imports/commit",
                Some(import_input(&source, invalid, json!([])))
            )
            .await
            .0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    assert_eq!(
        alice.call("GET", "/api/imports/history", None).await.1["batches"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    assert_eq!(
        alice.call("GET", "/api/entries", None).await.1["totals"]["transaction_count"],
        1
    );
    let reviewed = alice.call("GET", &path, None).await.1;
    assert_eq!(
        alice
            .call(
                "POST",
                &format!("{path}/remove"),
                Some(json!({"token":reviewed["token"],"selected_edited_ids":[id]}))
            )
            .await
            .1["removed"],
        1
    );
}

#[tokio::test]
async fn import_removal_only_includes_individually_selected_edited_entries() {
    let h = Harness::new().await;
    let mut alice = h.client("alice").await;
    let mut bob = h.client("bob").await;
    let source = alice.source("Individual edit fixture").await;
    let csv = "date,description,amount,external_id\n2026-11-01,First edited,-1,one\n2026-11-02,Second edited,-2,two\n2026-11-03,Third edited,-3,three\n2026-11-04,Unchanged,-4,four\n2026-11-05,Shared,-5,five\n";
    import_ok(&mut alice, &source, csv, json!([])).await;
    let batch = alice.call("GET", "/api/imports/history", None).await.1["batches"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let path = format!("/api/imports/history/{batch}");
    let removal = format!("{path}/remove");
    let rows = alice.call("GET", "/api/entries", None).await.1;
    let id_for = |description: &str| {
        rows["entries"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["description"] == description)
            .unwrap()["id"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    let first = id_for("First edited");
    let second = id_for("Second edited");
    let third = id_for("Third edited");
    let unchanged = id_for("Unchanged");
    let shared = id_for("Shared");
    for id in [&first, &second, &third] {
        assert_eq!(
            alice
                .call(
                    "PATCH",
                    &format!("/api/transactions/{id}"),
                    Some(json!({"field":"amount","value":"9.99","kind":"expense"}))
                )
                .await
                .0,
            StatusCode::NO_CONTENT
        );
    }
    import_ok(
        &mut alice,
        &source,
        "date,description,amount,external_id\n2026-11-05,Shared,-5,five\n",
        json!([]),
    )
    .await;
    let foreign = bob.entry(None, "2026-11-01", "1", "expense").await;
    let manual = alice.entry(None, "2026-11-01", "1", "expense").await;
    let review = alice.call("GET", &path, None).await.1;
    assert_eq!(review["edited_entries"].as_array().unwrap().len(), 3);
    assert_eq!(review["edited_entries"][0]["id"], third);
    assert_eq!(review["edited_entries"][0]["amount_cents"], "-999");
    assert!(
        review["removable_entries"]
            .as_array()
            .unwrap()
            .iter()
            .any(|entry| entry["id"] == shared && entry["overlapping"] == true)
    );
    for ids in [
        json!([first, foreign]),
        json!([first, manual]),
        json!([first, shared]),
        json!([first, unchanged]),
        json!([first, first]),
        json!(["missing"]),
    ] {
        assert_eq!(
            alice
                .call(
                    "POST",
                    &removal,
                    Some(json!({"token":review["token"],"selected_edited_ids":ids}))
                )
                .await
                .0,
            StatusCode::UNPROCESSABLE_ENTITY
        );
        assert_eq!(
            alice.call("GET", &path, None).await.1["removable"],
            2,
            "invalid selection must not delete unchanged entries"
        );
    }
    let large_selection: Vec<_> = (0..1000)
        .map(|n| format!("00000000-0000-0000-0000-{n:012}"))
        .collect();
    assert_eq!(
        alice
            .call(
                "POST",
                &removal,
                Some(json!({"token":review["token"],"selected_edited_ids":large_selection}))
            )
            .await
            .0,
        StatusCode::UNPROCESSABLE_ENTITY,
        "valid-sized batches reach selection validation, rather than a 16 KiB body rejection"
    );
    let result = alice
        .call(
            "POST",
            &removal,
            Some(json!({"token":review["token"],"selected_edited_ids":[first,third]})),
        )
        .await;
    assert_eq!(result.0, StatusCode::OK, "{}", result.1);
    assert_eq!(result.1["removed"], 4);
    let review = alice.call("GET", &path, None).await.1;
    assert_eq!(review["removable_entries"], json!([]));
    assert_eq!(review["edited_entries"].as_array().unwrap().len(), 1);
    assert_eq!(review["edited_entries"][0]["id"], second);
    assert_eq!(review["overlapping"], 0);
    assert_eq!(review["already_deleted"], 4);
    assert_eq!(
        alice.call("GET", "/api/entries", None).await.1["totals"]["transaction_count"],
        2
    );
}

#[tokio::test]
async fn dense_overlaps_keep_one_creator_and_do_not_block_batch_removal() {
    let h = Harness::new().await;
    let mut alice = h.client("alice").await;
    let source = alice.source("Dense overlapping synthetic exports").await;
    let csv = |ids: &[u32]| {
        format!(
            "date,description,amount,external_id\n{}",
            ids.iter()
                .map(|id| format!("2026-11-01,Purchase {id},-1,id-{id}\n"))
                .collect::<String>()
        )
    };
    let first = csv(&[1, 2, 3]);
    import_ok(&mut alice, &source, &first, json!([])).await;
    let creator: String = sqlx::query_scalar("SELECT id FROM import_batches WHERE source_id=?")
        .bind(&source)
        .fetch_one(&h.pool)
        .await
        .unwrap();
    import_ok(&mut alice, &source, &csv(&[2, 3, 4]), json!([])).await;
    let later: String =
        sqlx::query_scalar("SELECT id FROM import_batches WHERE source_id=? AND added=1")
            .bind(&source)
            .fetch_one(&h.pool)
            .await
            .unwrap();
    for ids in [&[4, 3, 2, 1][..], &[2, 1, 4, 3][..]] {
        import_ok(&mut alice, &source, &csv(ids), json!([])).await;
    }
    let path = format!("/api/imports/history/{creator}");
    let review = alice.call("GET", &path, None).await.1;
    assert_eq!(review["removable"], 3);
    assert_eq!(review["overlapping"], 3);
    assert!(
        review["removable_entries"]
            .as_array()
            .unwrap()
            .iter()
            .all(|entry| entry["overlapping"] == true)
    );
    // A later import owns only its new addition, not the overlapping original entries.
    let later_review = alice
        .call("GET", &format!("/api/imports/history/{later}"), None)
        .await
        .1;
    assert_eq!(later_review["removable"], 1);
    assert_eq!(
        later_review["removable_entries"][0]["description"],
        "Purchase 4"
    );
    assert_eq!(
        alice
            .call(
                "POST",
                &format!("{path}/remove"),
                Some(json!({"token":review["token"]}))
            )
            .await
            .1["removed"],
        3
    );
    let remaining = alice.call("GET", "/api/entries", None).await.1;
    assert_eq!(remaining["totals"]["transaction_count"], 1);
    assert_eq!(remaining["entries"][0]["description"], "Purchase 4");
    let later_review = alice
        .call("GET", &format!("/api/imports/history/{later}"), None)
        .await
        .1;
    assert_eq!(later_review["removable"], 1);
    let preview = alice
        .call(
            "POST",
            "/api/imports/preview",
            Some(import_input(&source, &first, json!([]))),
        )
        .await
        .1;
    assert!(
        preview["rows"]
            .as_array()
            .unwrap()
            .iter()
            .all(|row| row["status"] == "new")
    );
    assert_eq!(
        import_ok(&mut alice, &source, &first, json!([])).await["added"],
        3
    );
    assert_eq!(
        alice.call("GET", &path, None).await.1["removable"],
        0,
        "reimport creates new entries owned by the new import"
    );
    let later_path = format!("/api/imports/history/{later}");
    let later_review = alice.call("GET", &later_path, None).await.1;
    assert_eq!(
        alice
            .call(
                "POST",
                &format!("{later_path}/remove"),
                Some(json!({"token":later_review["token"]}))
            )
            .await
            .1["removed"],
        1
    );
    assert_eq!(
        alice.call("GET", "/api/entries", None).await.1["totals"]["transaction_count"],
        3,
        "removing the later import must not delete newly reimported entries"
    );
}

fn profile_layout() -> Value {
    json!({"date":"Booking date", "amount":"Value", "description":"Name", "external_id":"ID", "delimiter":";", "date_format":"DD.MM.YYYY", "decimal":",", "grouping":"."})
}

#[tokio::test]
async fn profiles_preserve_evidence_drafts_atomicity_and_history() {
    let h = Harness::new().await;
    let mut alice = h.client("alice").await;
    let source = alice.source("Synthetic export stream").await;
    let mut layout = profile_layout();
    layout["description_extra"] = json!(["Detail"]);
    let (status, profile) = alice
        .call(
            "POST",
            "/api/imports/profiles",
            Some(json!({"name":"Example layout","layout":layout})),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{profile}");
    let csv = "ID;Name;Value;Booking date;Reference;Detail\na;Example Cafe;-1.234,56;03.11.2026;Changed interpretation;Lunch order\nb;;2,01;04.11.2026;Another reference;  \n";
    let input = json!({"source_id":source,"csv":csv,"profile_id":profile["id"],"profile_revision":profile["revision"],"selected_records":[2,3]});
    let (status, preview) = alice
        .call("POST", "/api/imports/preview", Some(input.clone()))
        .await;
    assert_eq!(status, StatusCode::OK, "{preview}");
    assert_eq!(preview["rows"][0]["amount_cents"], "-123456");
    assert_eq!(
        preview["rows"][0]["description"],
        "Example Cafe — Lunch order"
    );
    let mut overlong = input.clone();
    overlong["csv"] = json!(
        csv.replace("Example Cafe", &"A".repeat(100))
            .replace("Lunch order", &"B".repeat(100))
    );
    let (status, preview_overlong) = alice
        .call("POST", "/api/imports/preview", Some(overlong))
        .await;
    assert_eq!(status, StatusCode::OK);
    assert!(preview_overlong["rows"][0]["error"].is_null());
    assert!(preview_overlong["rows"][0]["description_error"].is_string());
    assert!(preview["rows"][1]["description_error"].is_string());
    assert_eq!(preview["rows"][1]["status"], "new");
    assert_eq!(
        alice
            .call("POST", "/api/imports/commit", Some(input.clone()))
            .await
            .0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM transactions")
            .fetch_one(&h.pool)
            .await
            .unwrap(),
        0
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM import_batches")
            .fetch_one(&h.pool)
            .await
            .unwrap(),
        0
    );
    let mut edited = input.clone();
    edited["descriptions"] = json!({"2":"Lunch with Sam","3":"Synthetic refund"});
    let (status, result) = alice
        .call("POST", "/api/imports/commit", Some(edited.clone()))
        .await;
    assert_eq!(status, StatusCode::OK, "{result}");
    assert_eq!(result["added"], 2);
    assert_eq!(result["spending_cents"], "123456");
    let batch_query = format!(
        "/api/entries?import_batch={}",
        result["batch_id"].as_str().unwrap()
    );
    assert_eq!(
        alice.call("GET", &batch_query, None).await.1["entries"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    let mut other = h.client("bob").await;
    assert_eq!(
        other.call("GET", &batch_query, None).await.1["entries"],
        json!([])
    );
    let descriptions: Vec<String> =
        sqlx::query_scalar("SELECT description FROM transactions ORDER BY date")
            .fetch_all(&h.pool)
            .await
            .unwrap();
    assert_eq!(descriptions, ["Lunch with Sam", "Synthetic refund"]);
    let evidence: Vec<String> =
        sqlx::query_scalar("SELECT description FROM import_records ORDER BY date")
            .fetch_all(&h.pool)
            .await
            .unwrap();
    assert_eq!(evidence, ["Example Cafe — Lunch order", ""]);
    let snapshot: String = sqlx::query_scalar("SELECT interpretation FROM import_batches LIMIT 1")
        .fetch_one(&h.pool)
        .await
        .unwrap();
    assert_eq!(serde_json::from_str::<Value>(&snapshot).unwrap(), layout);
    let (_, repeated) = alice
        .call("POST", "/api/imports/preview", Some(input.clone()))
        .await;
    assert_eq!(repeated["rows"][0]["status"], "known");
    assert_eq!(repeated["rows"][1]["status"], "known");
    assert_eq!(
        alice
            .call("POST", "/api/imports/commit", Some(edited))
            .await
            .1["added"],
        0
    );
    // A different file with the same bank fields still uses original evidence.
    let mut overlap = input.clone();
    overlap["csv"] = json!(csv.replace("Changed interpretation", "Extra unrelated value"));
    let (_, preview) = alice
        .call("POST", "/api/imports/preview", Some(overlap))
        .await;
    assert_eq!(preview["rows"][0]["status"], "known");
    // Change the description mapping: the same file must conflict, never overwrite history.
    let mut changed_layout = layout.clone();
    changed_layout["description_extra"] = json!(["Detail", "Reference"]);
    let path = format!("/api/imports/profiles/{}", profile["id"].as_str().unwrap());
    let (status, updated) = alice
        .call(
            "PUT",
            &path,
            Some(json!({"name":"Updated", "layout":changed_layout, "revision":1})),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{updated}");
    assert_eq!(updated["id"], profile["id"]);
    assert_eq!(updated["revision"], 2);
    assert_eq!(
        alice
            .call("POST", "/api/imports/commit", Some(input.clone()))
            .await
            .0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    let mut changed = input;
    changed["profile_revision"] = json!(2);
    let (_, preview) = alice
        .call("POST", "/api/imports/preview", Some(changed.clone()))
        .await;
    assert_eq!(preview["rows"][0]["status"], "conflict");
    assert_eq!(
        alice
            .call("POST", "/api/imports/commit", Some(changed))
            .await
            .0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    let removal = Some(json!({"revision":2}));
    let mut bob = h.client("bob").await;
    assert_eq!(
        bob.call("DELETE", &path, removal.clone()).await.0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        alice
            .send("DELETE", &path, removal.clone(), false, ORIGIN)
            .await
            .0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        alice
            .call("DELETE", &path, Some(json!({"revision":1})))
            .await
            .0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    assert_eq!(
        alice.call("DELETE", &path, removal).await.0,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        alice.call("GET", "/api/imports/profiles", None).await.1,
        json!([])
    );
    let unchanged: String = sqlx::query_scalar("SELECT interpretation FROM import_batches LIMIT 1")
        .fetch_one(&h.pool)
        .await
        .unwrap();
    assert_eq!(unchanged, snapshot);
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM transactions")
            .fetch_one(&h.pool)
            .await
            .unwrap(),
        2
    );
}

#[tokio::test]
async fn profile_routes_enforce_ownership_csrf_and_compatible_headers() {
    let h = Harness::new().await;
    let mut alice = h.client("alice").await;
    let mut bob = h.client("bob").await;
    let source = alice.source("Alice synthetic").await;
    let bob_source = bob.source("Bob synthetic").await;
    let data = json!({"name":"Example","layout":profile_layout()});
    assert_eq!(
        alice
            .send(
                "POST",
                "/api/imports/profiles",
                Some(data.clone()),
                false,
                ORIGIN
            )
            .await
            .0,
        StatusCode::FORBIDDEN
    );
    let profile = alice
        .call("POST", "/api/imports/profiles", Some(data.clone()))
        .await
        .1;
    let path = format!("/api/imports/profiles/{}", profile["id"].as_str().unwrap());
    let mut update = data.clone();
    update["revision"] = json!(1);
    assert_eq!(
        bob.call("PUT", &path, Some(update.clone())).await.0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        alice
            .send("PUT", &path, Some(update.clone()), false, ORIGIN)
            .await
            .0,
        StatusCode::FORBIDDEN
    );
    let (_, bob_profiles) = bob.call("GET", "/api/imports/profiles", None).await;
    assert_eq!(bob_profiles, json!([]));
    let input = json!({"source_id":source,"csv":"Booking date;Value;Name;ID\n03.11.2026;-1,23;Example;a\n", "profile_id":profile["id"],"profile_revision":1});
    let mut foreign = input.clone();
    foreign["source_id"] = json!(bob_source);
    for endpoint in ["/api/imports/preview", "/api/imports/commit"] {
        assert_eq!(
            bob.call("POST", endpoint, Some(foreign.clone())).await.0,
            StatusCode::NOT_FOUND
        );
        foreign["profile_id"] = Value::Null;
        foreign["profile_revision"] = Value::Null;
        foreign["layout"] = profile_layout();
        if endpoint.ends_with("preview") {
            assert_eq!(
                alice.call("POST", endpoint, Some(foreign.clone())).await.0,
                StatusCode::NOT_FOUND
            );
        }
        foreign = input.clone();
        foreign["source_id"] = json!(bob_source);
    }
    let (status, _) = alice
        .call("POST", "/api/imports/preview", Some(input.clone()))
        .await;
    assert_eq!(status, StatusCode::OK);
    let mut bad = input.clone();
    bad["csv"] = json!("Booking date;Value;Other;ID\n03.11.2026;-1,23;Example;a\n");
    assert_eq!(
        alice
            .call("POST", "/api/imports/preview", Some(bad))
            .await
            .0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    let mut no_saved = input.clone();
    no_saved["profile_id"] = Value::Null;
    no_saved["profile_revision"] = Value::Null;
    no_saved["layout"] = profile_layout();
    assert_eq!(
        alice
            .call("POST", "/api/imports/commit", Some(no_saved))
            .await
            .0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    assert_eq!(
        alice.call("PUT", &path, Some(update.clone())).await.0,
        StatusCode::OK
    );
    assert_eq!(
        alice.call("PUT", &path, Some(update)).await.0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    assert_eq!(
        alice
            .call("POST", "/api/imports/preview", Some(input))
            .await
            .0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM import_records")
            .fetch_one(&h.pool)
            .await
            .unwrap(),
        0
    );
}

#[tokio::test]
async fn profile_drafts_do_not_change_matching_or_existing_entries() {
    let h = Harness::new().await;
    let mut alice = h.client("alice").await;
    let source = alice.source("Synthetic stream").await;
    let manual = alice.entry(None, "2026-11-03", "1.23", "expense").await;
    let profile = alice
        .call(
            "POST",
            "/api/imports/profiles",
            Some(json!({"name":"Layout","layout":profile_layout()})),
        )
        .await
        .1;
    let input = json!({"source_id":source,"csv":"Booking date;Value;Name;ID\n03.11.2026;-1,23;Synthetic entry;\n", "profile_id":profile["id"],"profile_revision":1,"selected_records":[2]});
    let (_, preview) = alice
        .call("POST", "/api/imports/preview", Some(input.clone()))
        .await;
    assert_eq!(preview["rows"][0]["status"], "review");
    let mut draft = input.clone();
    draft["descriptions"] = json!({"2":"User wording"});
    assert_eq!(
        alice
            .call("POST", "/api/imports/commit", Some(draft.clone()))
            .await
            .0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    draft["decisions"] = json!([{"record":2,"action":"match","transaction_id":manual}]);
    assert_eq!(
        alice
            .call("POST", "/api/imports/commit", Some(draft.clone()))
            .await
            .1["matched"],
        1
    );
    assert_eq!(
        sqlx::query_scalar::<_, String>("SELECT description FROM transactions WHERE id=?")
            .bind(&manual)
            .fetch_one(&h.pool)
            .await
            .unwrap(),
        "Synthetic entry"
    );
    let mut invalid = draft.clone();
    invalid["descriptions"] = json!({"99":"Foreign record"});
    assert_eq!(
        alice
            .call("POST", "/api/imports/commit", Some(invalid))
            .await
            .0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    let mut invalid = draft;
    invalid["descriptions"] = json!({"2":"  "});
    assert_eq!(
        alice
            .call("POST", "/api/imports/commit", Some(invalid))
            .await
            .0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    // A second owned profile cannot evade source duplicate protection.
    let second = alice
        .call(
            "POST",
            "/api/imports/profiles",
            Some(json!({"name":"Another","layout":profile_layout()})),
        )
        .await
        .1;
    let mut repeat = input;
    repeat["profile_id"] = second["id"].clone();
    assert_eq!(
        alice
            .call("POST", "/api/imports/preview", Some(repeat))
            .await
            .1["rows"][0]["status"],
        "known"
    );
}

async fn classification_item(client: &mut Client, kind: &str, name: &str) -> String {
    let (status, value) = client
        .call(
            "POST",
            "/api/classification",
            Some(json!({"kind":kind,"name":name,"color":"blue"})),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{value}");
    value["id"].as_str().unwrap().to_owned()
}
async fn classify(client: &mut Client, input: Value) {
    let (status, value) = client
        .call("POST", "/api/transactions/classify", Some(input))
        .await;
    assert_eq!(status, StatusCode::NO_CONTENT, "{value}");
}

#[tokio::test]
async fn monthly_budgets_reserve_savings_match_income_and_keep_unset_distinct() {
    let h = Harness::new().await;
    let mut alice = h.client("alice").await;
    let mut bob = h.client("bob").await;
    let groceries = classification_item(&mut alice, "category", "Budget groceries").await;
    let leisure = classification_item(&mut alice, "category", "Budget leisure").await;
    let salary = alice.entry(None, "2026-11-01", "1000", "income").await;
    let food = alice.entry(None, "2026-11-02", "100", "expense").await;
    let old = alice.entry(None, "2026-10-01", "50", "expense").await;
    classify(
        &mut alice,
        json!({"ids":[food,old],"action":"set_category","category_id":groceries}),
    )
    .await;
    let fun = alice.entry(None, "2026-11-03", "10", "expense").await;
    classify(
        &mut alice,
        json!({"ids":[fun],"action":"set_category","category_id":leisure}),
    )
    .await;
    alice.entry(None, "2026-11-04", "50", "expense").await;
    alice.entry(None, "2026-11-30", "200", "expense").await;
    let foreign = bob.entry(None, "2026-11-01", "999", "income").await;
    let read = "/api/budgets/2026-11?as_of=2026-11-24";
    let empty = alice.call("GET", read, None).await.1;
    assert_eq!(empty["revision"], 0);
    assert!(
        empty["categories"]
            .as_array()
            .unwrap()
            .iter()
            .all(|c| c["budget_cents"].is_null())
    );
    let mut draft = json!({"revision":0,"savings":"300","categories":[{"category_id":groceries,"amount":"300"},{"category_id":leisure,"amount":"0"}],"income":[{"id":null,"name":"Salary","amount":"2400","complete":false,"transaction_ids":[salary]},{"id":null,"name":"Freelance","amount":"200","complete":false,"transaction_ids":[]}]});
    assert_eq!(
        alice
            .send(
                "PUT",
                "/api/budgets/2026-11",
                Some(draft.clone()),
                false,
                ORIGIN
            )
            .await
            .0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        alice
            .call("PUT", "/api/budgets/2026-11", Some(draft.clone()))
            .await
            .0,
        StatusCode::OK
    );
    let plan = alice.call("GET", read, None).await.1;
    for (category, expected) in [(&groceries, "30000"), (&leisure, "0")] {
        let path = format!("/api/insights/trends?year=2026&category_id={category}");
        let (status, report) = alice.call("GET", &path, None).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(report["months"][10]["category_target_cents"], expected);
        assert_eq!(report["months"][11]["category_target_cents"], Value::Null);
        assert_eq!(bob.call("GET", &path, None).await.0, StatusCode::NOT_FOUND);
    }
    assert_eq!(plan["from_recorded_cents"], "54000");
    assert_eq!(plan["including_pending_cents"], "214000");
    assert_eq!(plan["unallocated_cents"], "200000");
    assert_eq!(plan["unbudgeted_spending_cents"], "5000");
    assert_eq!(plan["targeted_spending_cents"], "11000");
    assert_eq!(plan["budget_remaining_cents"], "19000");
    assert_eq!(plan["income_difference_cents"], "-160000");
    assert_eq!(plan["income"][0]["received_cents"], "100000");
    assert_eq!(plan["income"][0]["pending_cents"], "140000");
    let category = plan["categories"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["category"]["id"] == groceries)
        .unwrap();
    assert_eq!(category["remaining_cents"], "20000");
    assert_eq!(category["year_spending_cents"], "15000");
    assert_eq!(category["year_budgeted_spending_cents"], "10000");
    assert_eq!(category["budgeted_months"], 1);
    let zero = plan["categories"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["category"]["id"] == leisure)
        .unwrap();
    assert_eq!(zero["budget_cents"], "0");
    assert_eq!(zero["remaining_cents"], "-1000");
    assert_eq!(bob.call("GET", read, None).await.1["income"], json!([]));
    assert_eq!(
        alice
            .call("PUT", "/api/budgets/2026-11", Some(draft.clone()))
            .await
            .0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    draft["revision"] = plan["revision"].clone();
    for i in 0..2 {
        draft["income"][i]["id"] = plan["income"][i]["id"].clone();
    }
    let mut bad = draft.clone();
    bad["income"][1]["transaction_ids"] = json!([salary]);
    assert_eq!(
        alice.call("PUT", "/api/budgets/2026-11", Some(bad)).await.0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    let mut bad = draft.clone();
    bad["income"][0]["transaction_ids"] = json!([foreign]);
    assert_eq!(
        alice.call("PUT", "/api/budgets/2026-11", Some(bad)).await.0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    let mut bad = draft.clone();
    bad["categories"][0]["amount"] = json!("-1");
    assert_eq!(
        alice.call("PUT", "/api/budgets/2026-11", Some(bad)).await.0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    assert_eq!(
        alice.call("GET", read, None).await.1["revision"],
        plan["revision"]
    );
    draft["income"][0]["complete"] = json!(true);
    assert_eq!(
        alice
            .call("PUT", "/api/budgets/2026-11", Some(draft))
            .await
            .0,
        StatusCode::OK
    );
    assert_eq!(
        alice.call("GET", read, None).await.1["pending_income_cents"],
        "20000"
    );
    let through = alice
        .call("GET", "/api/budgets/2026-11?as_of=2026-11-30", None)
        .await
        .1;
    assert_eq!(through["spending_cents"], "36000");
    let preview = alice
        .call(
            "GET",
            &format!("/api/classification/{groceries}/deletion-preview"),
            None,
        )
        .await
        .1;
    assert_eq!(preview["budget_month_count"], 1);
    assert_eq!(
        alice
            .call(
                "DELETE",
                &format!("/api/classification/{groceries}"),
                Some(json!({"token":preview["token"]}))
            )
            .await
            .0,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        alice.call("GET", read, None).await.1["budget_total_cents"],
        "0"
    );
}

#[tokio::test]
async fn yearly_insights_and_average_splits_use_explicit_months_and_exact_cents() {
    let h = Harness::new().await;
    let mut alice = h.client("alice").await;
    let mut bob = h.client("bob").await;
    let a = classification_item(&mut alice, "category", "A pie").await;
    let b = classification_item(&mut alice, "category", "B pie").await;
    let jan = alice.entry(None, "2026-01-31", "10", "expense").await;
    let mar = alice.entry(None, "2026-03-31", "20", "expense").await;
    classify(
        &mut alice,
        json!({"ids":[jan],"action":"set_category","category_id":a}),
    )
    .await;
    classify(
        &mut alice,
        json!({"ids":[mar],"action":"set_category","category_id":b}),
    )
    .await;
    alice.entry(None, "2026-01-01", "0.01", "expense").await;
    alice.entry(None, "2026-02-01", "999", "expense").await;
    bob.entry(None, "2026-03-01", "8888", "expense").await;
    let path = "/api/insights/split?month=2026-03&as_of=2026-04-01&average_months=2026-01,2026-03";
    let (status, split) = alice.call("GET", path, None).await;
    assert_eq!(status, StatusCode::OK, "{split}");
    assert_eq!(split["current_total_cents"], "2000");
    assert_eq!(split["average_total_cents"], "1501");
    let sum: i64 = split["average"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["amount_cents"].as_str().unwrap().parse::<i64>().unwrap())
        .sum();
    assert_eq!(sum, 1501);
    assert_eq!(split["selected_months"], json!(["2026-01", "2026-03"]));
    let entries = alice
        .call(
            "GET",
            "/api/entries?months=2026-01,2026-03&entry_type=spending",
            None,
        )
        .await
        .1;
    assert_eq!(entries["totals"]["spending_cents"], "3001");
    assert_eq!(entries["totals"]["transaction_count"], 3);
    let (status, year) = alice
        .call(
            "GET",
            &format!("/api/insights/trends?year=2026&category_id={a}"),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{year}");
    assert_eq!(year["months"].as_array().unwrap().len(), 12);
    assert_eq!(year["months"][0]["month"], "2026-01");
    assert_eq!(year["months"][11]["month"], "2026-12");
    assert_eq!(year["months"][0]["category_spending_cents"], "1000");
    let empty = alice
        .call(
            "GET",
            "/api/insights/split?month=2026-03&as_of=2026-04-01&average_months=",
            None,
        )
        .await
        .1;
    assert_eq!(empty["average"], json!([]));
    assert_eq!(empty["average_total_cents"], "0");
    for bad in [
        "/api/insights/split?month=2026-03&as_of=2026-04-01&average_months=2026-04",
        "/api/insights/split?month=2026-03&as_of=2026-04-01&average_months=2025-12",
        "/api/entries?months=2026-01,2026-01",
        "/api/entries?months=2026-13",
        "/api/insights/trends?year=0000",
    ] {
        assert_eq!(
            alice.call("GET", bad, None).await.0,
            StatusCode::UNPROCESSABLE_ENTITY,
            "{bad}"
        );
    }
    let other = bob.call("GET", path, None).await.1;
    assert_eq!(other["current_total_cents"], "888800");
}

#[tokio::test]
async fn budgets_protect_receipt_lifecycle_foreign_targets_and_reviewed_deletion() {
    let h = Harness::new().await;
    let mut alice = h.client("alice").await;
    let mut bob = h.client("bob").await;
    let cat = classification_item(&mut alice, "category", "Budget archive").await;
    let foreign = classification_item(&mut bob, "category", "Private budget").await;
    let receipt = alice.entry(None, "2026-11-01", "100", "income").await;
    let mut draft = json!({"revision":0,"savings":"0","categories":[{"category_id":cat,"amount":"0"}],"income":[{"id":null,"name":"Expected","amount":"100","complete":false,"transaction_ids":[receipt]}]});
    let mut invalid = draft.clone();
    invalid["categories"][0]["category_id"] = json!(foreign);
    assert_eq!(
        alice
            .call("PUT", "/api/budgets/2026-11", Some(invalid))
            .await
            .0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        alice
            .call("PUT", "/api/budgets/2026-11", Some(draft.clone()))
            .await
            .0,
        StatusCode::OK
    );
    let saved = alice
        .call("GET", "/api/budgets/2026-11?as_of=2026-11-24", None)
        .await
        .1;
    let mut copied = draft.clone();
    copied["income"][0]["id"] = saved["income"][0]["id"].clone();
    copied["income"][0]["transaction_ids"] = json!([]);
    assert_eq!(
        alice
            .call("PUT", "/api/budgets/2026-12", Some(copied))
            .await
            .0,
        StatusCode::NOT_FOUND
    );
    let preview = alice
        .call(
            "GET",
            &format!("/api/classification/{cat}/deletion-preview"),
            None,
        )
        .await
        .1;
    draft["revision"] = saved["revision"].clone();
    draft["income"][0]["id"] = saved["income"][0]["id"].clone();
    draft["savings"] = json!("10");
    assert_eq!(
        alice
            .call("PUT", "/api/budgets/2026-11", Some(draft.clone()))
            .await
            .0,
        StatusCode::OK
    );
    assert_eq!(
        alice
            .call(
                "DELETE",
                &format!("/api/classification/{cat}"),
                Some(json!({"token":preview["token"]}))
            )
            .await
            .0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    alice
        .call(
            "PUT",
            &format!("/api/classification/{cat}"),
            Some(json!({"name":"Budget archive","color":"blue","archived":true})),
        )
        .await;
    draft["revision"] = json!(2);
    assert_eq!(
        alice
            .call("PUT", "/api/budgets/2026-11", Some(draft.clone()))
            .await
            .0,
        StatusCode::OK
    );
    let mut new_month = draft.clone();
    new_month["revision"] = json!(0);
    new_month["income"] = json!([]);
    assert_eq!(
        alice
            .call("PUT", "/api/budgets/2026-12", Some(new_month))
            .await
            .0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    // Simulate a normal ledger edit moving a previously matched receipt to another month.
    sqlx::query("UPDATE transactions SET date='2026-10-01' WHERE id=?")
        .bind(&receipt)
        .execute(&h.pool)
        .await
        .unwrap();
    let changed = alice
        .call("GET", "/api/budgets/2026-11?as_of=2026-11-24", None)
        .await
        .1;
    assert_eq!(changed["income"][0]["received_cents"], "0");
    assert_eq!(changed["income"][0]["pending_cents"], "10000");
    assert_eq!(changed["income"][0]["invalid_receipt_count"], 1);
    let october = json!({"revision":0,"savings":"0","categories":[],"income":[{"id":null,"name":"Moved receipt","amount":"100","complete":false,"transaction_ids":[receipt]}]});
    assert_eq!(
        alice
            .call("PUT", "/api/budgets/2026-10", Some(october))
            .await
            .0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    let mut anonymous = Client {
        app: h.app.clone(),
        cookie: None,
        csrf: None,
    };
    assert_eq!(
        anonymous
            .call("GET", "/api/budgets/2026-11?as_of=2026-11-24", None)
            .await
            .0,
        StatusCode::UNAUTHORIZED
    );
}

#[tokio::test]
async fn optional_import_sources_keep_repeats_and_review_cross_file_ids() {
    let h = Harness::new().await;
    let mut alice = h.client("alice").await;
    let mut bob = h.client("bob").await;
    let csv = "date,description,amount,external_id\n2026-11-01,Unspecified coffee,-3.50,bank-1\n2026-11-02,Unspecified salary,1000.00,bank-2\n";
    let input = json!({"csv":csv});
    let (status, preview) = alice
        .call("POST", "/api/imports/preview", Some(input.clone()))
        .await;
    assert_eq!(status, StatusCode::OK, "{preview}");
    assert_eq!(preview["rows"][0]["status"], "new");
    let result = alice
        .call("POST", "/api/imports/commit", Some(input.clone()))
        .await;
    assert_eq!(result.0, StatusCode::OK, "{}", result.1);
    assert_eq!(result.1["added"], 2);
    assert_eq!(alice.call("GET", "/api/sources", None).await.1, json!([]));
    let entries = alice.call("GET", "/api/entries", None).await.1;
    assert!(
        entries["entries"]
            .as_array()
            .unwrap()
            .iter()
            .all(|r| r["source_id"].is_null())
    );
    assert_eq!(
        alice
            .call("POST", "/api/imports/commit", Some(input.clone()))
            .await
            .1["known"],
        2
    );
    let overlap = json!({"csv":"date,description,amount,external_id\n2026-11-01,Unspecified coffee,-3.50,bank-1\n2026-11-03,Other bank purchase,-7.00,bank-2\n"});
    let preview = alice
        .call("POST", "/api/imports/preview", Some(overlap.clone()))
        .await
        .1;
    assert_eq!(preview["rows"][0]["status"], "review");
    assert_eq!(preview["rows"][1]["status"], "new");
    let mut matched = overlap;
    matched["decisions"] = json!([{"record":2,"action":"match","transaction_id":preview["rows"][0]["candidates"][0]["id"]}]);
    let committed = alice
        .call("POST", "/api/imports/commit", Some(matched))
        .await;
    assert_eq!(committed.0, StatusCode::OK, "{}", committed.1);
    assert_eq!(committed.1["matched"], 1);
    assert_eq!(committed.1["added"], 1);
    let history = alice.call("GET", "/api/imports/history", None).await.1;
    assert!(
        history["batches"]
            .as_array()
            .unwrap()
            .iter()
            .all(|b| b["source_name"] == "Not specified")
    );
    assert_eq!(
        bob.call("POST", "/api/imports/preview", Some(input))
            .await
            .1["rows"][0]["status"],
        "new"
    );
}

#[tokio::test]
async fn budget_receipt_changes_protect_imported_income_without_noop_revision_changes() {
    let h = Harness::new().await;
    let mut alice = h.client("alice").await;
    let csv =
        "date,description,amount,external_id\n2026-11-01,Imported budget salary,1000.00,salary-1\n";
    assert_eq!(
        alice
            .call("POST", "/api/imports/commit", Some(json!({"csv":csv})))
            .await
            .0,
        StatusCode::OK
    );
    let id = alice.call("GET", "/api/entries", None).await.1["entries"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let revision = |id: String, pool: SqlitePool| async move {
        sqlx::query_scalar::<_, i64>("SELECT revision FROM transactions WHERE id=?")
            .bind(id)
            .fetch_one(&pool)
            .await
            .unwrap()
    };
    let before = revision(id.clone(), h.pool.clone()).await;
    let mut plan = json!({"revision":0,"savings":"0","categories":[],"income":[{"id":null,"name":"Salary","amount":"1000","complete":false,"transaction_ids":[id]}]});
    assert_eq!(
        alice
            .call("PUT", "/api/budgets/2026-11", Some(plan.clone()))
            .await
            .0,
        StatusCode::OK
    );
    let after = revision(id.clone(), h.pool.clone()).await;
    assert_eq!(after, before + 1);
    let saved = alice
        .call("GET", "/api/budgets/2026-11?as_of=2026-11-24", None)
        .await
        .1;
    plan["revision"] = saved["revision"].clone();
    plan["income"][0]["id"] = saved["income"][0]["id"].clone();
    assert_eq!(
        alice
            .call("PUT", "/api/budgets/2026-11", Some(plan))
            .await
            .0,
        StatusCode::OK
    );
    assert_eq!(revision(id, h.pool.clone()).await, after);
    let batch = alice.call("GET", "/api/imports/history", None).await.1["batches"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let review = alice
        .call("GET", &format!("/api/imports/history/{batch}"), None)
        .await
        .1;
    assert_eq!(review["edited"], 1);
}

#[tokio::test]
async fn insight_trends_cover_rolling_months_categories_ownership_and_boundaries() {
    let h = Harness::new().await;
    let mut alice = h.client("alice").await;
    let mut bob = h.client("bob").await;
    let food = classification_item(&mut alice, "category", "Food trend").await;
    let tag = classification_item(&mut alice, "label", "Shared").await;
    let tag2 = classification_item(&mut alice, "label", "Other").await;
    let foreign = classification_item(&mut bob, "category", "Foreign trend").await;
    for (date, amount, kind) in [
        ("2025-10-31", "12.34", "expense"),
        ("2025-12-31", "10", "expense"),
        ("2026-01-01", "20", "expense"),
        ("2026-01-31", "100", "income"),
    ] {
        let entry = alice.entry(None, date, amount, kind).await;
        classify(
            &mut alice,
            json!({"ids":[entry],"action":"set_category","category_id":food}),
        )
        .await;
        classify(
            &mut alice,
            json!({"ids":[entry],"action":"add_labels","label_ids":[tag,tag2]}),
        )
        .await;
    }
    alice.entry(None, "2026-03-31", "5", "expense").await;
    alice.entry(None, "2025-09-30", "999", "expense").await;
    alice.entry(None, "2026-04-01", "888", "expense").await;
    bob.entry(None, "2026-01-01", "9999", "expense").await;
    alice
        .call(
            "PUT",
            &format!("/api/classification/{food}"),
            Some(json!({"name":"Food trend","color":"blue","archived":true})),
        )
        .await;
    let path = format!("/api/insights/trends?month=2026-03&months=6&category_id={food}");
    let (status, report) = alice.call("GET", &path, None).await;
    assert_eq!(status, StatusCode::OK, "{report}");
    assert_eq!(report["category"]["archived"], true);
    let months = report["months"].as_array().unwrap();
    assert_eq!(months.len(), 6);
    assert_eq!(months[0]["month"], "2025-10");
    assert_eq!(months[5]["month"], "2026-03");
    assert_eq!(
        months
            .iter()
            .map(|m| m["category_spending_cents"].as_str().unwrap())
            .collect::<Vec<_>>(),
        vec!["1234", "0", "1000", "2000", "0", "0"]
    );
    assert_eq!(months[1]["transaction_count"], 0);
    assert_eq!(months[3]["income_cents"], "10000");
    assert_eq!(months[3]["spending_cents"], "2000");
    assert_eq!(months[3]["net_cents"], "8000");
    assert_eq!(months[3]["category_entry_count"], 1);
    let expenses = alice.call("GET", &format!("/api/entries?start=2026-01-01&end=2026-01-31&category_ids={food}&entry_type=spending"), None).await.1;
    assert_eq!(
        expenses["totals"]["spending_cents"],
        months[3]["category_spending_cents"]
    );
    let uncategorized = alice
        .call("GET", "/api/insights/trends?month=2026-03", None)
        .await
        .1;
    assert_eq!(uncategorized["category"], Value::Null);
    assert_eq!(uncategorized["months"][5]["category_spending_cents"], "500");
    assert_eq!(uncategorized["months"][3]["category_spending_cents"], "0");
    for (filter, expected) in [
        (
            format!("month=2026-03&category_id={foreign}"),
            StatusCode::NOT_FOUND,
        ),
        (
            format!("month=2026-03&category_id={tag}"),
            StatusCode::NOT_FOUND,
        ),
        (
            "month=2026-03&category_id=bad".into(),
            StatusCode::UNPROCESSABLE_ENTITY,
        ),
        (
            "month=2026-03&months=5".into(),
            StatusCode::UNPROCESSABLE_ENTITY,
        ),
        ("month=0000-01".into(), StatusCode::UNPROCESSABLE_ENTITY),
        ("month=2026-13".into(), StatusCode::UNPROCESSABLE_ENTITY),
    ] {
        assert_eq!(
            alice
                .call("GET", &format!("/api/insights/trends?{filter}"), None)
                .await
                .0,
            expected
        );
    }
    let minimum = alice
        .call("GET", "/api/insights/trends?month=0001-02&months=12", None)
        .await
        .1;
    assert_eq!(minimum["months"].as_array().unwrap().len(), 2);
    assert_eq!(minimum["months"][0]["month"], "0001-01");
    alice.entry(None, "9999-12-31", "0.01", "expense").await;
    let maximum = alice
        .call("GET", "/api/insights/trends?month=9999-12&months=12", None)
        .await
        .1;
    assert_eq!(maximum["months"].as_array().unwrap().len(), 12);
    assert_eq!(maximum["months"][11]["spending_cents"], "1");
    let other = bob
        .call("GET", "/api/insights/trends?month=2026-03", None)
        .await
        .1;
    assert_eq!(other["months"][3]["spending_cents"], "999900");
    let mut anonymous = Client {
        app: h.app.clone(),
        cookie: None,
        csrf: None,
    };
    assert_eq!(
        anonymous.call("GET", &path, None).await.0,
        StatusCode::UNAUTHORIZED
    );
}

#[tokio::test]
async fn insight_trends_preserve_large_cents_and_reject_monthly_overflow() {
    let h = Harness::new().await;
    let mut alice = h.client("alice").await;
    let mut bob = h.client("bob").await;
    alice
        .entry(None, "2026-11-01", "90071992547409.92", "expense")
        .await;
    alice.entry(None, "2026-11-02", "0.01", "expense").await;
    let report = alice
        .call("GET", "/api/insights/trends?month=2026-11", None)
        .await
        .1;
    assert_eq!(
        report["months"][5]["category_spending_cents"],
        "9007199254740993"
    );
    assert_eq!(report["months"][5]["net_cents"], "-9007199254740993");
    bob.entry(None, "2026-11-01", "92233720368547758.07", "expense")
        .await;
    bob.entry(None, "2026-11-02", "0.01", "expense").await;
    assert_eq!(
        bob.call("GET", "/api/insights/trends?month=2026-11", None)
            .await
            .0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
}

#[tokio::test]
async fn category_spending_partitions_month_and_drills_into_owned_expenses() {
    let h = Harness::new().await;
    let mut alice = h.client("alice").await;
    let mut bob = h.client("bob").await;
    let food = classification_item(&mut alice, "category", "Groceries").await;
    let travel = classification_item(&mut alice, "category", "Travel").await;
    let unused = classification_item(&mut alice, "category", "Unused").await;
    let label_a = classification_item(&mut alice, "label", "Essential").await;
    let label_b = classification_item(&mut alice, "label", "Local").await;
    let first = alice.entry(None, "2026-11-01", "100.01", "expense").await;
    let last = alice.entry(None, "2026-11-30", "0.02", "expense").await;
    let train = alice.entry(None, "2026-11-15", "25", "expense").await;
    let income = alice.entry(None, "2026-11-15", "500", "income").await;
    alice.entry(None, "2026-11-20", "25", "expense").await;
    alice.entry(None, "2026-10-31", "999", "expense").await;
    alice.entry(None, "2026-12-01", "999", "expense").await;
    alice.entry(None, "2026-01-01", "500", "income").await;
    let foreign = bob.entry(None, "2026-11-01", "9999", "expense").await;
    let foreign_category = classification_item(&mut bob, "category", "Private category").await;
    classify(
        &mut bob,
        json!({"ids":[foreign],"action":"set_category","category_id":foreign_category}),
    )
    .await;
    classify(
        &mut alice,
        json!({"ids":[first,last,income],"action":"set_category","category_id":food}),
    )
    .await;
    classify(
        &mut alice,
        json!({"ids":[train],"action":"set_category","category_id":travel}),
    )
    .await;
    classify(
        &mut alice,
        json!({"ids":[first],"action":"add_labels","label_ids":[label_a,label_b]}),
    )
    .await;
    assert_eq!(
        alice
            .call(
                "PUT",
                &format!("/api/classification/{travel}"),
                Some(json!({"name":"Travel","color":"blue","archived":true}))
            )
            .await
            .0,
        StatusCode::NO_CONTENT
    );

    let (status, dashboard) = alice
        .call("GET", "/api/dashboard?month=2026-11", None)
        .await;
    assert_eq!(status, StatusCode::OK, "{dashboard}");
    let categories = dashboard["spending_categories"].as_array().unwrap();
    assert_eq!(categories.len(), 3); // Unused categories are not empty bars.
    assert!(categories.iter().all(|r| r["category"]["id"] != unused));
    assert_eq!(categories[0]["category"]["id"], food);
    assert_eq!(categories[0]["spending_cents"], "10003");
    assert_eq!(categories[0]["entry_count"], 2);
    assert_eq!(categories[0]["share_percent"], "66.7");
    assert_eq!(categories[1]["category"]["id"], travel);
    assert_eq!(categories[1]["category"]["archived"], true);
    assert_eq!(categories[2]["category"], Value::Null);
    assert_eq!(categories[2]["spending_cents"], "2500");
    assert_eq!(categories[2]["share_percent"], "16.7");
    let sum: i64 = categories
        .iter()
        .map(|r| {
            r["spending_cents"]
                .as_str()
                .unwrap()
                .parse::<i64>()
                .unwrap()
        })
        .sum();
    assert_eq!(sum.to_string(), dashboard["monthly"]["spending_cents"]);
    assert_eq!(sum, 15003);
    for row in categories {
        let filter = row["category"]["id"]
            .as_str()
            .map_or("uncategorized=true".into(), |id| {
                format!("category_ids={id}")
            });
        let path = format!(
            "/api/entries?start=2026-11-01&end=2026-11-30&entry_type=spending&{filter}&page_size=1"
        );
        let (status, entries) = alice.call("GET", &path, None).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(entries["totals"]["spending_cents"], row["spending_cents"]);
        assert_eq!(entries["totals"]["transaction_count"], row["entry_count"]);
        assert_eq!(entries["totals"]["income_cents"], "0");
    }
    let income = alice
        .call(
            "GET",
            &format!(
                "/api/entries?start=2026-11-01&end=2026-11-30&entry_type=income&category_ids={food}"
            ),
            None,
        )
        .await
        .1;
    assert_eq!(income["totals"]["income_cents"], "50000");
    assert_eq!(income["totals"]["spending_cents"], "0");
    assert_eq!(
        alice
            .call("GET", "/api/entries?entry_type=invalid", None)
            .await
            .0,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        alice
            .call(
                "GET",
                &format!("/api/entries?entry_type=spending&category_ids={foreign_category}"),
                None
            )
            .await
            .0,
        StatusCode::NOT_FOUND
    );
    let other = bob
        .call("GET", "/api/dashboard?month=2026-11", None)
        .await
        .1;
    assert_eq!(other["spending_categories"].as_array().unwrap().len(), 1);
    assert_eq!(
        other["spending_categories"][0]["category"]["id"],
        foreign_category
    );
    for month in ["2026-01", "2025-01"] {
        let empty = alice
            .call("GET", &format!("/api/dashboard?month={month}"), None)
            .await
            .1;
        assert_eq!(empty["spending_categories"], json!([]));
    }
    let max_date = alice.entry(None, "9999-12-31", "0.01", "expense").await;
    classify(
        &mut alice,
        json!({"ids":[max_date],"action":"set_category","category_id":food}),
    )
    .await;
    let maximum = alice
        .call("GET", "/api/dashboard?month=9999-12", None)
        .await
        .1;
    assert_eq!(maximum["spending_categories"][0]["spending_cents"], "1");
}

#[tokio::test]
async fn category_spending_preserves_cents_above_javascript_integer_precision() {
    let h = Harness::new().await;
    let mut alice = h.client("alice").await;
    alice
        .entry(None, "2026-11-01", "90071992547409.92", "expense")
        .await;
    alice.entry(None, "2026-11-02", "0.01", "expense").await;
    let (status, dashboard) = alice
        .call("GET", "/api/dashboard?month=2026-11", None)
        .await;
    assert_eq!(status, StatusCode::OK, "{dashboard}");
    assert_eq!(
        dashboard["spending_categories"][0]["spending_cents"],
        "9007199254740993"
    );
    assert_eq!(
        dashboard["spending_categories"][0]["share_percent"],
        "100.0"
    );
}

#[tokio::test]
async fn classification_partitions_categories_without_multiplying_overlapping_labels() {
    let h = Harness::new().await;
    let mut alice = h.client("alice").await;
    let mut bob = h.client("bob").await;
    let food = classification_item(&mut alice, "category", "Eating out").await;
    let hotel = classification_item(&mut alice, "category", "Accommodation").await;
    let italy = classification_item(&mut alice, "label", "Italy 2027").await;
    let holiday = classification_item(&mut alice, "label", "Holiday").await;
    let dinner = alice.entry(None, "2026-11-01", "40", "expense").await;
    let room = alice.entry(None, "2026-11-02", "120", "expense").await;
    alice.entry(None, "2026-11-03", "25", "expense").await;
    bob.entry(None, "2026-11-01", "999", "expense").await;
    classify(
        &mut alice,
        json!({"ids":[dinner],"action":"set_category","category_id":food}),
    )
    .await;
    classify(
        &mut alice,
        json!({"ids":[room],"action":"set_category","category_id":hotel}),
    )
    .await;
    classify(
        &mut alice,
        json!({"ids":[dinner,room],"action":"add_labels","label_ids":[italy]}),
    )
    .await;
    classify(
        &mut alice,
        json!({"ids":[dinner],"action":"add_labels","label_ids":[holiday]}),
    )
    .await;
    let any = alice
        .call(
            "GET",
            &format!("/api/entries?label_ids={italy},{holiday}&label_match=any&page_size=1"),
            None,
        )
        .await
        .1;
    assert_eq!(any["totals"]["spending_cents"], "16000");
    assert_eq!(any["totals"]["transaction_count"], 2);
    assert_eq!(any["entries"].as_array().unwrap().len(), 1);
    let all = alice
        .call(
            "GET",
            &format!("/api/entries?label_ids={italy},{holiday}&label_match=all"),
            None,
        )
        .await
        .1;
    assert_eq!(all["totals"]["spending_cents"], "4000");
    assert_eq!(all["entries"][0]["category"]["id"], food);
    assert_eq!(all["entries"][0]["labels"].as_array().unwrap().len(), 2);
    let uncategorized = alice
        .call(
            "GET",
            "/api/entries?uncategorized=true&unlabeled=true",
            None,
        )
        .await
        .1;
    assert_eq!(uncategorized["totals"]["spending_cents"], "2500");
    let combined = alice
        .call(
            "GET",
            &format!("/api/entries?category_ids={food},{hotel}&uncategorized=true"),
            None,
        )
        .await
        .1;
    assert_eq!(combined["totals"]["spending_cents"], "18500");
    classify(
        &mut alice,
        json!({"ids":[dinner],"action":"set_category","category_id":hotel}),
    )
    .await;
    let empty = alice
        .call("GET", &format!("/api/entries?category_ids={food}"), None)
        .await
        .1;
    assert_eq!(empty["totals"]["spending_cents"], "0");
    classify(
        &mut alice,
        json!({"ids":[dinner],"action":"remove_labels","label_ids":[holiday]}),
    )
    .await;
    let retained = alice
        .call("GET", &format!("/api/entries?label_ids={italy}"), None)
        .await
        .1;
    assert_eq!(retained["totals"]["spending_cents"], "16000");
    assert_eq!(
        bob.call("GET", "/api/classification", None).await.1["labels"],
        json!([])
    );
    assert_eq!(
        bob.call("GET", &format!("/api/entries?label_ids={italy}"), None)
            .await
            .0,
        StatusCode::NOT_FOUND
    );
}

#[tokio::test]
async fn transaction_editor_saves_a_delta_atomically_and_checks_ownership() {
    let h = Harness::new().await;
    let mut alice = h.client("alice").await;
    let mut bob = h.client("bob").await;
    let id = alice.entry(None, "2026-11-01", "10", "expense").await;
    let path = format!("/api/transactions/{id}");
    let source = alice.source("Receipt source").await;
    let category = classification_item(&mut alice, "category", "Dining").await;
    let label = classification_item(&mut alice, "label", "Trip").await;
    let other_label = classification_item(&mut alice, "label", "Work").await;
    let foreign_label = classification_item(&mut bob, "label", "Foreign").await;

    // These edits may have arrived after the editor loaded its draft.
    assert_eq!(
        alice
            .call(
                "PATCH",
                &path,
                Some(json!({"field":"source","value":source}))
            )
            .await
            .0,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        alice
            .call(
                "POST",
                "/api/transactions/classify",
                Some(json!({
                    "ids":[id],"action":"add_labels","label_ids":[other_label]
                }))
            )
            .await
            .0,
        StatusCode::NO_CONTENT
    );
    let edit = json!({
        "changes":[{"field":"amount","value":"12.34","kind":"expense"},{"field":"date","value":"2026-11-02"}],
        "category":{"id":category},
        "add_label_ids":[label]
    });
    assert_eq!(
        bob.call("PATCH", &path, Some(edit.clone())).await.0,
        StatusCode::NOT_FOUND
    );
    let mut rejected = edit.clone();
    rejected["add_label_ids"] = json!([label, foreign_label]);
    assert_eq!(
        alice.call("PATCH", &path, Some(rejected)).await.0,
        StatusCode::NOT_FOUND
    );
    let rows = "/api/transactions?month=2026-11";
    let before = alice.call("GET", rows, None).await.1;
    assert_eq!(before[0]["amount_cents"], "-1000");
    assert_eq!(before[0]["date"], "2026-11-01");
    assert_eq!(before[0]["category"], json!(null));
    assert_eq!(before[0]["labels"].as_array().unwrap().len(), 1);
    assert_eq!(before[0]["labels"][0]["id"], other_label);

    assert_eq!(
        alice.call("PATCH", &path, Some(edit)).await.0,
        StatusCode::NO_CONTENT
    );
    let after = alice.call("GET", rows, None).await.1;
    assert_eq!(after[0]["amount_cents"], "-1234");
    assert_eq!(after[0]["date"], "2026-11-02");
    assert_eq!(after[0]["source_id"], source);
    assert_eq!(after[0]["category"]["id"], category);
    assert_eq!(after[0]["labels"][0]["id"], label);
    assert_eq!(after[0]["labels"][1]["id"], other_label);
}

#[tokio::test]
async fn classification_ownership_archiving_validation_and_atomicity() {
    let h = Harness::new().await;
    let mut alice = h.client("alice").await;
    let mut bob = h.client("bob").await;
    let label = classification_item(&mut alice, "label", "Italy").await;
    let category = classification_item(&mut alice, "category", "Food").await;
    let entry = alice.entry(None, "2026-11-01", "10", "expense").await;
    let foreign = bob.entry(None, "2026-11-01", "20", "expense").await;
    for input in [
        json!({"ids":[entry,foreign],"action":"add_labels","label_ids":[label]}),
        json!({"ids":[entry],"action":"add_labels","label_ids":[category]}),
    ] {
        assert_eq!(
            alice
                .call("POST", "/api/transactions/classify", Some(input))
                .await
                .0,
            StatusCode::NOT_FOUND
        );
    }
    assert_eq!(
        alice.call("GET", "/api/entries", None).await.1["entries"][0]["labels"],
        json!([])
    );
    assert_eq!(
        bob.call(
            "PUT",
            &format!("/api/classification/{label}"),
            Some(json!({"name":"Other","color":"sage","archived":true}))
        )
        .await
        .0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        alice
            .send(
                "POST",
                "/api/transactions/classify",
                Some(json!({"ids":[entry],"action":"add_labels","label_ids":[label]})),
                false,
                ORIGIN
            )
            .await
            .0,
        StatusCode::FORBIDDEN
    );
    classify(
        &mut alice,
        json!({"ids":[entry],"action":"add_labels","label_ids":[label]}),
    )
    .await;
    let revision: i64 = sqlx::query_scalar("SELECT revision FROM transactions WHERE id=?")
        .bind(&entry)
        .fetch_one(&h.pool)
        .await
        .unwrap();
    classify(
        &mut alice,
        json!({"ids":[entry],"action":"add_labels","label_ids":[label]}),
    )
    .await;
    let unchanged: i64 = sqlx::query_scalar("SELECT revision FROM transactions WHERE id=?")
        .bind(&entry)
        .fetch_one(&h.pool)
        .await
        .unwrap();
    assert_eq!(
        revision, unchanged,
        "adding an existing label is not an edit"
    );
    assert_eq!(
        alice
            .call(
                "PUT",
                &format!("/api/classification/{label}"),
                Some(json!({"name":"Italy 2027","color":"clay","archived":true}))
            )
            .await
            .0,
        StatusCode::NO_CONTENT
    );
    let entries = alice
        .call("GET", &format!("/api/entries?label_ids={label}"), None)
        .await
        .1;
    assert_eq!(entries["entries"][0]["labels"][0]["name"], "Italy 2027");
    assert_eq!(entries["entries"][0]["labels"][0]["archived"], true);
    let second = alice.entry(None, "2026-11-02", "5", "expense").await;
    assert_eq!(
        alice
            .call(
                "POST",
                "/api/transactions/classify",
                Some(json!({"ids":[second],"action":"add_labels","label_ids":[label]}))
            )
            .await
            .0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    for input in [
        json!({"kind":"label","name":"  ITALY 2027  ","color":"blue"}),
        json!({"kind":"category","name":" Uncategorized ","color":"sage"}),
        json!({"kind":"label","name":"Invalid","color":"neon"}),
    ] {
        assert_eq!(
            alice
                .call("POST", "/api/classification", Some(input))
                .await
                .0,
            StatusCode::UNPROCESSABLE_ENTITY
        );
    }
    assert_eq!(
        alice
            .call(
                "POST",
                "/api/transactions/classify",
                Some(json!({"ids":[entry,entry],"action":"set_category","category_id":category}))
            )
            .await
            .0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    assert_eq!(
        alice
            .call(
                "GET",
                &format!("/api/entries?label_ids={label}&unlabeled=true"),
                None
            )
            .await
            .0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    let mut invalid = classified_entry_input(&label);
    invalid["category_id"] = json!(label);
    assert_eq!(
        alice
            .call("POST", "/api/transactions", Some(invalid))
            .await
            .0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        alice.call("GET", "/api/entries", None).await.1["totals"]["transaction_count"],
        2
    );
}
fn classified_entry_input(label: &str) -> Value {
    json!({"description":"Synthetic classified entry","date":"2026-11-01","amount":"9","kind":"expense","label_ids":[label]})
}

#[tokio::test]
async fn classification_setup_and_import_edits_preserve_history_and_matching() {
    let h = Harness::new().await;
    let mut alice = h.client("alice").await;
    assert_eq!(
        alice.call("GET", "/api/classification", None).await.1["setup_complete"],
        false
    );
    let defaults = json!({"categories":["Food"],"labels":["Holiday"]});
    for _ in 0..2 {
        assert_eq!(
            alice
                .call("POST", "/api/classification/setup", Some(defaults.clone()))
                .await
                .0,
            StatusCode::NO_CONTENT
        );
    }
    let catalog = alice.call("GET", "/api/classification", None).await.1;
    assert_eq!(catalog["categories"].as_array().unwrap().len(), 1);
    let category = catalog["categories"][0]["id"].as_str().unwrap();
    let label = catalog["labels"][0]["id"].as_str().unwrap();
    let source = alice.source("Synthetic classified import").await;
    let csv =
        "date,description,amount,external_id\n2026-11-01,Imported synthetic dinner,-40,dinner\n";
    let input = json!({"source_id":source,"csv":csv});
    assert_eq!(
        alice
            .call("POST", "/api/imports/commit", Some(input.clone()))
            .await
            .0,
        StatusCode::OK
    );
    let batch = alice.call("GET", "/api/imports/history", None).await.1["batches"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let path = format!("/api/imports/history/{batch}");
    let initial = alice.call("GET", &path, None).await.1;
    let entry = initial["removable_entries"][0]["id"].as_str().unwrap();
    classify(
        &mut alice,
        json!({"ids":[entry],"action":"set_category","category_id":category}),
    )
    .await;
    classify(
        &mut alice,
        json!({"ids":[entry],"action":"add_labels","label_ids":[label]}),
    )
    .await;
    let current = alice.call("GET", &path, None).await.1;
    assert_eq!(current["edited"], 1);
    assert_eq!(current["removable"], 0);
    assert_eq!(
        alice
            .call(
                "POST",
                &format!("{path}/remove"),
                Some(json!({"token":initial["token"],"selected_edited_ids":[]}))
            )
            .await
            .0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    assert_eq!(
        alice
            .call("POST", "/api/imports/commit", Some(input))
            .await
            .0,
        StatusCode::OK
    );
    let entries = alice.call("GET", "/api/entries", None).await.1;
    assert_eq!(entries["totals"]["transaction_count"], 1);
    assert_eq!(entries["entries"][0]["category"]["id"], category);
    assert_eq!(entries["entries"][0]["labels"][0]["id"], label);
    let mut manual = classified_entry_input(label);
    manual["category_id"] = json!(category);
    let (status, added) = alice.call("POST", "/api/transactions", Some(manual)).await;
    assert_eq!(status, StatusCode::CREATED, "{added}");
    let manual_id = added["id"].as_str().unwrap();
    assert_eq!(
        alice
            .call(
                "PATCH",
                &format!("/api/transactions/{manual_id}"),
                Some(json!({"field":"description","value":"Updated synthetic entry"}))
            )
            .await
            .0,
        StatusCode::NO_CONTENT
    );
    let current = alice.call("GET", "/api/entries", None).await.1;
    let manual = current["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["id"] == manual_id)
        .unwrap();
    assert_eq!(manual["category"]["id"], category);
    assert_eq!(manual["labels"][0]["id"], label);
    assert!(manual["source_id"].is_null());
    assert_eq!(
        alice
            .call("GET", "/api/transactions?month=2026-11", None)
            .await
            .1[0]["category"]["id"],
        category
    );
}

#[tokio::test]
async fn import_classification_drafts_commit_atomically_and_preserve_repeat_edits() {
    let h = Harness::new().await;
    let mut alice = h.client("alice").await;
    let category = classification_item(&mut alice, "category", "Dinner").await;
    let label = classification_item(&mut alice, "label", "Italy").await;
    let source = alice.source("Synthetic labeled import").await;
    let csv = "date,description,amount,external_id\n2026-11-01,Dinner,-40,dinner\n2026-11-02,Hotel,-120,hotel\n2026-11-03,Later,-25,later\n";
    let input = json!({"source_id":source,"csv":csv,"selected_records":[2,3],"classifications":{"2":{"category_id":category,"label_ids":[label]},"3":{"label_ids":[label]}}});
    let preview = alice
        .call("POST", "/api/imports/preview", Some(input.clone()))
        .await;
    assert_eq!(preview.0, StatusCode::OK);
    assert_eq!(
        alice.call("GET", "/api/entries", None).await.1["totals"]["transaction_count"],
        0,
        "preview/cancel creates no ledger entries"
    );
    let (status, outcome) = alice
        .call("POST", "/api/imports/commit", Some(input.clone()))
        .await;
    assert_eq!(status, StatusCode::OK, "{outcome}");
    assert_eq!(outcome["added"], 2);
    assert_eq!(outcome["excluded"], 1);
    let entries = alice
        .call("GET", &format!("/api/entries?label_ids={label}"), None)
        .await
        .1;
    assert_eq!(entries["totals"]["spending_cents"], "16000");
    let dinner = entries["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["description"] == "Dinner")
        .unwrap();
    assert_eq!(dinner["category"]["id"], category);
    let id = dinner["id"].as_str().unwrap();
    let batch = alice.call("GET", "/api/imports/history", None).await.1["batches"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let detail = format!("/api/imports/history/{batch}");
    let original = alice.call("GET", &detail, None).await.1;
    assert_eq!(
        original["removable"], 2,
        "initial classification is part of the import baseline"
    );
    assert_eq!(original["edited"], 0);
    classify(
        &mut alice,
        json!({"ids":[id],"action":"remove_labels","label_ids":[label]}),
    )
    .await;
    assert_eq!(alice.call("GET", &detail, None).await.1["edited"], 1);
    let repeated = alice.call("POST", "/api/imports/commit", Some(input)).await;
    assert_eq!(repeated.0, StatusCode::OK);
    assert_eq!(repeated.1["known"], 2);
    assert_eq!(repeated.1["added"], 0);
    let current = alice.call("GET", "/api/entries", None).await.1;
    let dinner = current["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["id"] == id)
        .unwrap();
    assert_eq!(dinner["category"]["id"], category);
    assert_eq!(
        dinner["labels"],
        json!([]),
        "a retry must not restore a manually removed label"
    );
}

#[tokio::test]
async fn import_classification_rejects_foreign_archived_wrong_kind_and_non_additions() {
    let h = Harness::new().await;
    let mut alice = h.client("alice").await;
    let mut bob = h.client("bob").await;
    let own_label = classification_item(&mut alice, "label", "Own").await;
    let category = classification_item(&mut alice, "category", "Food").await;
    let foreign_label = classification_item(&mut bob, "label", "Private").await;
    let source = alice.source("Draft ownership fixture").await;
    let csv =
        "date,description,amount,external_id\n2026-11-01,First,-1,one\n2026-11-02,Second,-2,two\n";
    for (drafts, status) in [
        (
            json!({"2":{"label_ids":[own_label]},"3":{"label_ids":[foreign_label]}}),
            StatusCode::NOT_FOUND,
        ),
        (
            json!({"2":{"category_id":own_label}}),
            StatusCode::NOT_FOUND,
        ),
        (json!({"2":{"label_ids":[category]}}), StatusCode::NOT_FOUND),
        (
            json!({"2":{"label_ids":[own_label,own_label]}}),
            StatusCode::UNPROCESSABLE_ENTITY,
        ),
        (
            json!({"99":{"label_ids":[own_label]}}),
            StatusCode::UNPROCESSABLE_ENTITY,
        ),
    ] {
        assert_eq!(
            alice
                .call(
                    "POST",
                    "/api/imports/commit",
                    Some(json!({"source_id":source,"csv":csv,"classifications":drafts}))
                )
                .await
                .0,
            status
        );
        assert_eq!(
            alice.call("GET", "/api/entries", None).await.1["totals"]["transaction_count"],
            0
        );
        assert_eq!(
            alice.call("GET", "/api/imports/history", None).await.1["batches"],
            json!([])
        );
    }
    assert_eq!(alice.call("POST","/api/imports/commit",Some(json!({"source_id":source,"csv":csv,"selected_records":[2],"classifications":{"3":{"label_ids":[own_label]}}}))).await.0,StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        alice
            .call(
                "PUT",
                &format!("/api/classification/{own_label}"),
                Some(json!({"name":"Own","color":"blue","archived":true}))
            )
            .await
            .0,
        StatusCode::NO_CONTENT
    );
    assert_eq!(alice.call("POST","/api/imports/commit",Some(json!({"source_id":source,"csv":csv,"classifications":{"3":{"label_ids":[own_label]}}}))).await.0,StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        alice.call("GET", "/api/entries", None).await.1["totals"]["transaction_count"],
        0,
        "failure after the first insertion rolls back every entry"
    );
    let manual = alice.entry(None, "2026-11-01", "1", "expense").await;
    classify(
        &mut alice,
        json!({"ids":[manual],"action":"set_category","category_id":category}),
    )
    .await;
    let matched_csv = "date,description,amount,external_id\n2026-11-01,Synthetic entry,-1,match\n";
    let mut input = json!({"source_id":source,"csv":matched_csv,"selected_records":[2],"decisions":[{"record":2,"action":"match","transaction_id":manual}],"classifications":{"2":{"category_id":null}}});
    assert_eq!(
        alice
            .call("POST", "/api/imports/commit", Some(input.clone()))
            .await
            .0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    input.as_object_mut().unwrap().remove("classifications");
    assert_eq!(
        alice
            .call("POST", "/api/imports/commit", Some(input))
            .await
            .0,
        StatusCode::OK
    );
    assert_eq!(
        alice.call("GET", "/api/entries", None).await.1["entries"][0]["category"]["id"],
        category
    );
}

async fn label_rule(
    client: &mut Client,
    name: &str,
    category: &str,
    labels: &[&str],
    source: Option<&str>,
) -> String {
    let (status,value)=client.call("POST","/api/rules",Some(json!({"name":name,"operator":"contains_word","pattern":"coffee","category_id":category,"label_ids":labels,"source_id":source,"enabled":true}))).await;
    assert_eq!(status, StatusCode::CREATED, "{value}");
    value["id"].as_str().unwrap().into()
}

#[tokio::test]
async fn history_rule_suggestions_match_owned_recorded_entries_and_keep_application_explicit() {
    let h = Harness::new().await;
    let mut alice = h.client("alice").await;
    let mut bob = h.client("bob").await;
    let groceries = classification_item(&mut alice, "category", "Groceries").await;
    let leisure = classification_item(&mut alice, "category", "Leisure").await;
    let source = alice.source("History scan fixture").await;
    let csv = "date,description,amount,external_id\n2026-03-01,Market North 771,-4,id-market\n";
    assert_eq!(
        import_ok(&mut alice, &source, csv, json!([])).await["added"],
        1
    );
    for (date, description, category) in [
        ("2026-03-06", "POS MARKET NORTH 115", None),
        ("2026-03-07", "Market North 222", Some(groceries.as_str())),
        ("2026-03-08", "Orchard Bakery", None),
        ("2026-03-09", "ORCHARD BAKERY", None),
        ("2026-03-10", "Orchard Bakery", Some(groceries.as_str())),
        ("2026-03-11", "Copper Cinema", None),
        ("2026-03-12", "Copper Cinema", None),
        ("2026-03-13", "Copper Cinema", Some(groceries.as_str())),
        ("2026-03-14", "Copper Cinema", Some(leisure.as_str())),
        ("2026-03-15", "Alpine Books", None),
        ("2026-03-16", "Alpine Books", None),
        ("2026-03-17", "Harbor Coffee", None),
        ("2026-03-18", "Harbor Coffee", None),
        ("2026-03-19", "Harbor Coffee", Some(leisure.as_str())),
        ("2026-03-20", "PAYMENT", None),
        ("2026-03-21", "PAYMENT", None),
        ("2026-03-22", "CARD PAYMENT 000", None),
        ("2026-03-23", "CARD PAYMENT 999", None),
        ("2026-03-24", "One-off Gelato", None),
    ] {
        let (status, entry) = alice
            .call(
                "POST",
                "/api/transactions",
                Some(json!({
                    "description": description, "date": date, "amount": "7", "kind": "expense"
                })),
            )
            .await;
        assert_eq!(status, StatusCode::CREATED, "{entry}");
        if let Some(category_id) = category {
            classify(
                &mut alice,
                json!({"ids":[entry["id"]],"action":"set_category","category_id":category_id}),
            )
            .await;
        }
    }
    for day in ["2026-03-25", "2026-03-26"] {
        assert_eq!(
            bob.call(
                "POST",
                "/api/transactions",
                Some(json!({
                    "description":"Market North 771","date":day,"amount":"80","kind":"expense"
                }))
            )
            .await
            .0,
            StatusCode::CREATED
        );
    }
    let mut covered = String::new();
    for (name, pattern, category) in [
        ("Books as groceries", "alpine books", &groceries),
        ("Books as leisure", "alpine books", &leisure),
        ("Coffee as groceries", "harbor coffee", &groceries),
    ] {
        let (status, result) = alice.call("POST", "/api/rules", Some(json!({
            "name":name,"operator":"equals","pattern":pattern,"category_id":category,"enabled":true
        }))).await;
        assert_eq!(status, StatusCode::CREATED, "{result}");
        if pattern == "harbor coffee" {
            covered = result["id"].as_str().unwrap().into();
        }
    }
    let (status, suggestions) = alice
        .call("GET", "/api/rules/history-suggestions", None)
        .await;
    assert_eq!(status, StatusCode::OK, "{suggestions}");
    let groups = suggestions.as_array().unwrap();
    assert_eq!(groups.len(), 5, "{suggestions}");
    let group = |pattern: &str| groups.iter().find(|row| row["pattern"] == pattern).unwrap();
    let market = group("market north");
    assert_eq!(market["operator"], "contains");
    assert_eq!(market["source_id"], Value::Null);
    assert_eq!(market["uncategorized_count"], 2);
    assert_eq!(market["match_count"], 3);
    assert_eq!(market["category_id"], groceries);
    assert_eq!(market["examples"][0]["description"], "POS MARKET NORTH 115");
    assert_eq!(market["examples"][1]["description"], "Market North 771");
    assert_eq!(group("orchard bakery")["operator"], "equals");
    assert_eq!(group("orchard bakery")["category_id"], groceries);
    assert_eq!(group("copper cinema")["category_id"], Value::Null);
    let conflict = group("alpine books");
    assert_eq!(conflict["conflicting_rules"].as_array().unwrap().len(), 2);
    assert_eq!(conflict["covered_by"], Value::Null);
    assert_eq!(conflict["category_id"], Value::Null);
    assert_eq!(group("harbor coffee")["covered_by"]["id"], covered);

    let (_, bob_groups) = bob
        .call("GET", "/api/rules/history-suggestions", None)
        .await;
    assert_eq!(bob_groups.as_array().unwrap().len(), 1);
    assert_eq!(bob_groups[0]["match_count"], 2);
    assert_eq!(bob_groups[0]["category_id"], Value::Null);
    let market_draft = json!({
        "name":"Market from history","operator":"contains","pattern":"market north",
        "category_id":groceries,"enabled":true
    });
    let (status, preview) = alice
        .call("POST", "/api/rules/preview", Some(market_draft.clone()))
        .await;
    assert_eq!(status, StatusCode::OK, "{preview}");
    assert_eq!(preview["match_count"], market["match_count"]);
    assert_eq!(
        preview["uncategorized_count"],
        market["uncategorized_count"]
    );
    assert_eq!(preview["uncategorized_examples"], market["examples"]);
    assert_eq!(
        alice.call("POST", "/api/rules", Some(market_draft)).await.0,
        StatusCode::CREATED
    );
    let (_, after_save) = alice
        .call("GET", "/api/rules/history-suggestions", None)
        .await;
    let market_after = after_save
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["pattern"] == "market north")
        .unwrap();
    assert_eq!(
        market_after["uncategorized_count"], 2,
        "saving leaves history intact"
    );
    assert_eq!(market_after["covered_by"]["name"], "Market from history");

    let (status, preview) = alice
        .call("GET", &format!("/api/rules/{covered}/apply-preview"), None)
        .await;
    assert_eq!(status, StatusCode::OK, "{preview}");
    assert_eq!(preview["affected_entries"], 2);
    assert_eq!(
        alice
            .call(
                "POST",
                &format!("/api/rules/{covered}/apply"),
                Some(json!({"token":preview["token"]}))
            )
            .await
            .0,
        StatusCode::NO_CONTENT
    );
    let (_, entries) = alice
        .call("GET", "/api/entries?q=Harbor%20Coffee", None)
        .await;
    let entries = entries["entries"].as_array().unwrap();
    assert_eq!(entries.len(), 3);
    assert_eq!(entries[0]["category"]["id"], leisure);
    assert!(
        entries[1..]
            .iter()
            .all(|row| row["category"]["id"] == groceries)
    );
}

#[tokio::test]
async fn rules_merge_labels_detect_conflicts_and_enforce_source_and_user_ownership() {
    let h = Harness::new().await;
    let mut alice = h.client("alice").await;
    let mut bob = h.client("bob").await;
    let food = classification_item(&mut alice, "category", "Food").await;
    let shopping = classification_item(&mut alice, "category", "Shopping").await;
    let essential = classification_item(&mut alice, "label", "Essential").await;
    let trip = classification_item(&mut alice, "label", "Trip").await;
    let source = alice.source("Synthetic scoped source").await;
    let foreign = bob.source("Private other source").await;
    label_rule(&mut alice, "Coffee", &food, &[&essential], None).await;
    label_rule(
        &mut alice,
        "Coffee overlap",
        &food,
        &[&trip, &essential],
        None,
    )
    .await;
    label_rule(&mut alice, "Scoped coffee", &shopping, &[], Some(&source)).await;
    let suggest = |source: Option<&str>| json!({"description":"COFFEE-shop","source_id":source});
    let plan = alice
        .call("POST", "/api/rules/suggest", Some(suggest(None)))
        .await
        .1;
    assert_eq!(plan["category_id"], food);
    assert_eq!(plan["conflict"], false);
    assert_eq!(plan["label_ids"].as_array().unwrap().len(), 2);
    let conflict = alice
        .call("POST", "/api/rules/suggest", Some(suggest(Some(&source))))
        .await
        .1;
    assert_eq!(conflict["conflict"], true);
    assert!(conflict["category_id"].is_null());
    assert_eq!(
        alice
            .call("POST", "/api/rules/suggest", Some(suggest(Some(&foreign))))
            .await
            .0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        bob.call("GET", "/api/rules", None).await.1["rules"],
        json!([])
    );
    assert_eq!(
        bob.call("POST", "/api/rules/suggest", Some(suggest(None)))
            .await
            .1["matched_rules"],
        json!([])
    );
    assert_eq!(
        alice
            .call(
                "POST",
                "/api/rules/suggest",
                Some(json!({"description":"coffeeshop"}))
            )
            .await
            .1["matched_rules"],
        json!([])
    );
    let input = json!({"name":"Invalid foreign target","operator":"equals","pattern":"coffee","category_id":classification_item(&mut bob,"category","Private").await,"label_ids":[],"enabled":true});
    assert_eq!(
        alice.call("POST", "/api/rules", Some(input)).await.0,
        StatusCode::NOT_FOUND
    );
    let input = json!({"name":"Literal rule","operator":"contains","pattern":"coffee","category_id":food,"label_ids":[],"enabled":true});
    assert_eq!(
        alice
            .send("POST", "/api/rules", Some(input), false, ORIGIN)
            .await
            .0,
        StatusCode::FORBIDDEN
    );
}

#[tokio::test]
async fn import_rules_pin_previews_resolve_conflicts_and_preserve_manual_overrides() {
    let h = Harness::new().await;
    let mut alice = h.client("alice").await;
    let food = classification_item(&mut alice, "category", "Food").await;
    let shopping = classification_item(&mut alice, "category", "Shopping").await;
    let label = classification_item(&mut alice, "label", "Coffee").await;
    let rule = label_rule(&mut alice, "Coffee", &food, &[&label], None).await;
    let source = alice.source("Synthetic rules import").await;
    let mut input = json!({"source_id":source,"csv":"date,description,amount,external_id\n2026-11-01,Corner coffee,-8.40,coffee-one\n","selected_records":[2]});
    let preview = alice
        .call("POST", "/api/imports/preview", Some(input.clone()))
        .await
        .1;
    assert_eq!(preview["rows"][0]["rule_suggestions"]["category_id"], food);
    input["rules_revision"] = preview["rules_revision"].clone();
    assert_eq!(
        alice
            .call("POST", "/api/imports/commit", Some(input))
            .await
            .0,
        StatusCode::OK
    );
    let entries = alice.call("GET", "/api/entries", None).await.1;
    assert_eq!(entries["entries"][0]["category"]["id"], food);
    assert_eq!(entries["entries"][0]["labels"][0]["id"], label);
    let batch = alice.call("GET", "/api/imports/history", None).await.1["batches"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_eq!(
        alice
            .call("GET", &format!("/api/imports/history/{batch}"), None)
            .await
            .1["edited"],
        0
    );
    label_rule(&mut alice, "Other coffee category", &shopping, &[], None).await;
    let mut input = json!({"source_id":source,"csv":"date,description,amount,external_id\n2026-11-02,Corner coffee,-8.40,coffee-two\n","selected_records":[2]});
    let preview = alice
        .call("POST", "/api/imports/preview", Some(input.clone()))
        .await
        .1;
    assert_eq!(preview["rows"][0]["rule_suggestions"]["conflict"], true);
    input["rules_revision"] = preview["rules_revision"].clone();
    assert_eq!(
        alice
            .call("POST", "/api/imports/commit", Some(input.clone()))
            .await
            .0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    input["classifications"] = json!({"2":{"category_id":null,"label_ids":[],"category_confirmed":true,"labels_confirmed":true}});
    assert_eq!(
        alice
            .call("POST", "/api/imports/commit", Some(input))
            .await
            .0,
        StatusCode::OK
    );
    let entries = alice.call("GET", "/api/entries", None).await.1;
    assert!(entries["entries"][0]["category"].is_null());
    assert_eq!(entries["entries"][0]["labels"], json!([]));
    let mut input = json!({"source_id":source,"csv":"date,description,amount,external_id\n2026-11-03,Corner coffee,-8.40,coffee-three\n"});
    input["rules_revision"] = alice
        .call("POST", "/api/imports/preview", Some(input.clone()))
        .await
        .1["rules_revision"]
        .clone();
    let stored = alice.call("GET", "/api/rules", None).await.1;
    let old = stored["rules"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["id"] == rule)
        .unwrap();
    let edit = json!({"name":"Coffee paused","operator":"contains_word","pattern":"coffee","category_id":food,"label_ids":[label],"enabled":false,"revision":old["revision"]});
    assert_eq!(
        alice
            .call("PUT", &format!("/api/rules/{rule}"), Some(edit.clone()))
            .await
            .0,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        alice
            .call("PUT", &format!("/api/rules/{rule}"), Some(edit))
            .await
            .0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    assert_eq!(
        alice
            .call("POST", "/api/imports/commit", Some(input))
            .await
            .0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    assert_eq!(
        alice.call("GET", "/api/entries", None).await.1["totals"]["transaction_count"],
        2
    );
}

#[tokio::test]
async fn import_rule_drafts_use_consistent_added_entries_and_respect_owned_rules() {
    let h = Harness::new().await;
    let mut alice = h.client("alice").await;
    let mut bob = h.client("bob").await;
    let food = classification_item(&mut alice, "category", "Food").await;
    let shopping = classification_item(&mut alice, "category", "Shopping").await;
    let first = classification_item(&mut alice, "label", "First").await;
    let second = classification_item(&mut alice, "label", "Second").await;
    let source = alice.source("Synthetic draft source").await;
    let bob_food = classification_item(&mut bob, "category", "Food").await;
    for (client, pattern, category) in [
        (&mut bob, "Café", &bob_food),
        (&mut alice, "Bakery", &shopping),
    ] {
        assert_eq!(
            client
                .call(
                    "POST",
                    "/api/rules",
                    Some(json!({
                        "name":pattern,"pattern":pattern,"operator":"equals","category_id":category,
                        "enabled":true
                    }))
                )
                .await
                .0,
            StatusCode::CREATED
        );
    }
    let input = json!({
        "source_id":source,
        "csv":concat!(
            "date,description,amount,external_id\n",
            "2026-11-01,Original café,-1.00,a\n",
            "2026-11-02,CAFÉ,-2.00,b\n",
            "2026-11-03,One-off,-3.00,c\n",
            "2026-11-04,One-off,-4.00,d\n",
            "2026-11-05,Mixed,-5.00,e\n",
            "2026-11-06,Mixed,-6.00,f\n",
            "2026-11-07,No classification,-7.00,g\n",
            "2026-11-08,No classification,-8.00,h\n",
            "2026-11-09,Bakery,-9.00,i\n",
            "2026-11-10,Bakery,-10.00,j\n",
        ),
        "selected_records":[2,3,4,6,7,8,9,10,11],
        "descriptions":{"2":"  Café  "},
        "classifications":{
            "2":{"category_id":food,"label_ids":[first,second]},
            "3":{"category_id":food,"label_ids":[second,first]},
            "4":{"category_id":food},
            "6":{"category_id":food},
            "7":{"category_id":food,"label_ids":[first]},
            "10":{"category_id":food},
            "11":{"category_id":food}
        }
    });
    let (status, outcome) = alice
        .call("POST", "/api/imports/commit", Some(input.clone()))
        .await;
    assert_eq!(status, StatusCode::OK);
    let drafts = outcome["rule_drafts"].as_array().unwrap();
    assert_eq!(drafts.len(), 1);
    let draft = &drafts[0];
    assert_eq!(draft["description"], "Café");
    assert_eq!(draft["entry_count"], 2);
    assert_eq!(draft["source_id"], source);
    assert_eq!(draft["category_id"], food);
    assert_eq!(draft["label_ids"].as_array().unwrap().len(), 2);
    assert_eq!(draft["examples"][0]["description"], "Café");
    assert_eq!(draft["examples"][1]["amount_cents"], "-200");
    assert_eq!(
        alice.call("GET", "/api/rules", None).await.1["rules"]
            .as_array()
            .unwrap()
            .len(),
        1
    );

    let (_, retry) = alice.call("POST", "/api/imports/commit", Some(input)).await;
    assert_eq!(retry["added"], 0);
    assert_eq!(retry["rule_drafts"], json!([]));

    assert_eq!(
        alice.call("POST", "/api/rules", Some(json!({
            "name":"Café rule","pattern":draft["description"],"operator":"equals","source_id":source,
            "category_id":draft["category_id"],"label_ids":draft["label_ids"],"enabled":true
        }))).await.0,
        StatusCode::CREATED
    );
    let mut next = json!({"source_id":source,"csv":concat!(
        "date,description,amount,external_id\n",
        "2026-11-11,Café,-1.00,k\n",
        "2026-11-12,CAFÉ,-2.00,l\n",
    )});
    let (_, preview) = alice
        .call("POST", "/api/imports/preview", Some(next.clone()))
        .await;
    assert_eq!(preview["rows"][0]["rule_suggestions"]["category_id"], food);
    next["rules_revision"] = preview["rules_revision"].clone();
    let (status, outcome) = alice.call("POST", "/api/imports/commit", Some(next)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(outcome["added"], 2);
    assert_eq!(outcome["rule_drafts"], json!([]));
}

#[tokio::test]
async fn import_rule_patterns_require_consistent_confirmed_additions() {
    let h = Harness::new().await;
    let mut alice = h.client("alice").await;
    let food = classification_item(&mut alice, "category", "Food").await;
    let shopping = classification_item(&mut alice, "category", "Shopping").await;
    let label = classification_item(&mut alice, "label", "Weekend").await;
    let (status, outcome) = alice.call("POST", "/api/imports/commit", Some(json!({
        "csv":concat!(
            "date,description,amount,external_id\n",
            "2026-11-01,Market North 201,-1.00,a\n",
            "2026-11-02,MARKET NORTH 202,-2.00,b\n",
            "2026-11-03,POS MARKET NORTH,-3.00,c\n",
            "2026-11-04,Corner Café 031,-4.00,d\n",
            "2026-11-05,Corner Café 032,-5.00,e\n",
            "2026-11-06,POS Corner Café,-6.00,f\n",
            "2026-11-07,POS Market North returns,-7.00,g\n",
        ),
        "selected_records":[2,3,4,5,6,7],
        "classifications":{
            "2":{"category_id":food,"category_confirmed":true,"rule_pattern":"Market North"},
            "3":{"category_id":food,"category_confirmed":true,"rule_pattern":"Market North","label_ids":[label]},
            "4":{"category_id":food},
            "5":{"category_id":food,"category_confirmed":true,"rule_pattern":"Corner Café"},
            "6":{"category_id":food,"category_confirmed":true,"rule_pattern":"Corner Café"},
            "7":{"category_id":shopping}
        }
    }))).await;
    assert_eq!(status, StatusCode::OK);
    let drafts = outcome["rule_drafts"].as_array().unwrap();
    assert_eq!(drafts.len(), 1);
    assert_eq!(drafts[0]["description"], "Market North");
    assert_eq!(drafts[0]["operator"], "contains");
    assert_eq!(drafts[0]["entry_count"], 3);
    assert_eq!(drafts[0]["category_id"], food);
    assert_eq!(drafts[0]["label_ids"], json!([]));
}

#[tokio::test]
async fn rules_history_requires_fresh_review_and_preserves_existing_categories_and_labels() {
    let h = Harness::new().await;
    let mut alice = h.client("alice").await;
    let mut bob = h.client("bob").await;
    let food = classification_item(&mut alice, "category", "Food").await;
    let shopping = classification_item(&mut alice, "category", "Shopping").await;
    let label = classification_item(&mut alice, "label", "Coffee").await;
    let manual_label = classification_item(&mut alice, "label", "Manual").await;
    let first = alice.entry(None, "2026-11-01", "10", "expense").await;
    let second = alice.entry(None, "2026-11-02", "20", "expense").await;
    for id in [&first, &second] {
        assert_eq!(
            alice
                .call(
                    "PATCH",
                    &format!("/api/transactions/{id}"),
                    Some(json!({"field":"description","value":"Coffee purchase"}))
                )
                .await
                .0,
            StatusCode::NO_CONTENT
        );
    }
    classify(
        &mut alice,
        json!({"ids":[second],"action":"set_category","category_id":shopping}),
    )
    .await;
    classify(
        &mut alice,
        json!({"ids":[second],"action":"add_labels","label_ids":[manual_label]}),
    )
    .await;
    let rule = label_rule(&mut alice, "Coffee history", &food, &[&label], None).await;
    assert_eq!(
        bob.call("GET", &format!("/api/rules/{rule}/apply-preview"), None)
            .await
            .0,
        StatusCode::NOT_FOUND
    );
    let bob_entry = bob.entry(None, "2026-11-01", "999", "expense").await;
    bob.call(
        "PATCH",
        &format!("/api/transactions/{bob_entry}"),
        Some(json!({"field":"description","value":"Coffee purchase"})),
    )
    .await;
    let preview=alice.call("POST","/api/rules/preview",Some(json!({"name":"Preview coffee","operator":"contains_word","pattern":"coffee","category_id":food,"label_ids":[label],"enabled":true}))).await;
    assert_eq!(preview.0, StatusCode::OK);
    assert_eq!(preview.1["match_count"], 2);
    let path = format!("/api/rules/{rule}/apply-preview");
    let preview = alice.call("GET", &path, None).await.1;
    assert_eq!(preview["affected_entries"], 2);
    alice
        .call(
            "PATCH",
            &format!("/api/transactions/{first}"),
            Some(json!({"field":"date","value":"2026-11-03"})),
        )
        .await;
    assert_eq!(
        alice
            .call(
                "POST",
                &format!("/api/rules/{rule}/apply"),
                Some(json!({"token":preview["token"]}))
            )
            .await
            .0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    let fresh = alice.call("GET", &path, None).await.1;
    assert_eq!(
        alice
            .call(
                "POST",
                &format!("/api/rules/{rule}/apply"),
                Some(json!({"token":fresh["token"]}))
            )
            .await
            .0,
        StatusCode::NO_CONTENT
    );
    let entries = alice.call("GET", "/api/entries", None).await.1;
    let rows = entries["entries"].as_array().unwrap();
    assert_eq!(
        rows.iter().find(|e| e["id"] == first).unwrap()["category"]["id"],
        food
    );
    let retained = rows.iter().find(|e| e["id"] == second).unwrap();
    assert_eq!(retained["category"]["id"], shopping);
    assert_eq!(retained["labels"].as_array().unwrap().len(), 2);
    assert_eq!(
        alice.call("GET", &path, None).await.1["affected_entries"],
        0
    );
    let current = alice.call("GET", "/api/rules", None).await.1["rules"][0].clone();
    assert_eq!(
        alice
            .call(
                "DELETE",
                &format!("/api/rules/{rule}"),
                Some(json!({"revision":current["revision"]}))
            )
            .await
            .0,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        alice.call("GET", "/api/rules", None).await.1["rules"],
        json!([])
    );
    assert_eq!(
        alice.call("GET", "/api/entries", None).await.1["totals"]["spending_cents"],
        "3000"
    );
}

#[tokio::test]
async fn classification_deletion_previews_counts_pauses_rules_and_rechecks_changes() {
    let h = Harness::new().await;
    let mut alice = h.client("alice").await;
    let mut bob = h.client("bob").await;
    let food = classification_item(&mut alice, "category", "Food").await;
    let label = classification_item(&mut alice, "label", "Trip").await;
    let one = alice.entry(None, "2026-11-01", "10", "expense").await;
    let two = alice.entry(None, "2026-11-02", "20", "expense").await;
    classify(
        &mut alice,
        json!({"ids":[one,two],"action":"set_category","category_id":food}),
    )
    .await;
    classify(
        &mut alice,
        json!({"ids":[one,two],"action":"add_labels","label_ids":[label]}),
    )
    .await;
    let rule = label_rule(&mut alice, "Food rule", &food, &[&label], None).await;
    let path = format!("/api/classification/{food}/deletion-preview");
    let preview = alice.call("GET", &path, None).await.1;
    assert_eq!(preview["entry_count"], 2);
    assert_eq!(preview["rule_count"], 1);
    assert_eq!(bob.call("GET", &path, None).await.0, StatusCode::NOT_FOUND);
    classify(
        &mut alice,
        json!({"ids":[one],"action":"set_category","category_id":null}),
    )
    .await;
    assert_eq!(
        alice
            .call(
                "DELETE",
                &format!("/api/classification/{food}"),
                Some(json!({"token":preview["token"]}))
            )
            .await
            .0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    let fresh = alice.call("GET", &path, None).await.1;
    assert_eq!(
        alice
            .call(
                "DELETE",
                &format!("/api/classification/{food}"),
                Some(json!({"token":fresh["token"]}))
            )
            .await
            .0,
        StatusCode::NO_CONTENT
    );
    let rows = alice.call("GET", "/api/entries", None).await.1;
    assert_eq!(rows["totals"]["spending_cents"], "3000");
    assert!(
        rows["entries"]
            .as_array()
            .unwrap()
            .iter()
            .all(|e| e["category"].is_null() && e["labels"].as_array().unwrap().len() == 1)
    );
    let rules = alice.call("GET", "/api/rules", None).await.1;
    let paused = rules["rules"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["id"] == rule)
        .unwrap();
    assert_eq!(paused["enabled"], false);
    assert!(paused["category_id"].is_null());
    let fresh = alice
        .call(
            "GET",
            &format!("/api/classification/{label}/deletion-preview"),
            None,
        )
        .await
        .1;
    assert_eq!(fresh["entry_count"], 2);
    assert_eq!(
        alice
            .call(
                "DELETE",
                &format!("/api/classification/{label}"),
                Some(json!({"token":fresh["token"]}))
            )
            .await
            .0,
        StatusCode::NO_CONTENT
    );
    assert!(
        alice.call("GET", "/api/entries", None).await.1["entries"]
            .as_array()
            .unwrap()
            .iter()
            .all(|e| e["labels"] == json!([]))
    );
    assert_eq!(
        alice.call("GET", "/api/rules", None).await.1["rules"][0]["label_ids"],
        json!([])
    );
}

#[tokio::test]
async fn archiving_rule_targets_pauses_without_resuming_on_restore() {
    let h = Harness::new().await;
    let mut alice = h.client("alice").await;
    let food = classification_item(&mut alice, "category", "Food").await;
    label_rule(&mut alice, "Coffee", &food, &[], None).await;
    for archived in [true, false] {
        assert_eq!(
            alice
                .call(
                    "PUT",
                    &format!("/api/classification/{food}"),
                    Some(json!({"name":"Food","color":"sage","archived":archived}))
                )
                .await
                .0,
            StatusCode::NO_CONTENT
        );
    }
    assert_eq!(
        alice.call("GET", "/api/rules", None).await.1["rules"][0]["enabled"],
        false
    );
    assert_eq!(
        alice
            .call(
                "POST",
                "/api/rules/suggest",
                Some(json!({"description":"coffee"}))
            )
            .await
            .1["matched_rules"],
        json!([])
    );
}

impl Client {
    async fn export_csv(&self) -> (StatusCode, String) {
        let mut request = Request::builder().uri("/api/exports/entries.csv");
        if let Some(cookie) = &self.cookie {
            request = request.header("cookie", cookie);
        }
        let response = self
            .app
            .clone()
            .oneshot(request.body(Body::empty()).unwrap())
            .await
            .unwrap();
        let status = response.status();
        assert_eq!(response.headers()["cache-control"], "no-store");
        if status == StatusCode::OK {
            assert_eq!(
                response.headers()["content-type"],
                "text/csv; charset=utf-8"
            );
            assert!(
                response.headers()["content-disposition"]
                    .to_str()
                    .unwrap()
                    .contains("attachment")
            );
        }
        (
            status,
            String::from_utf8(
                response
                    .into_body()
                    .collect()
                    .await
                    .unwrap()
                    .to_bytes()
                    .to_vec(),
            )
            .unwrap(),
        )
    }
}

fn csv_records(input: &str) -> Vec<Vec<String>> {
    csv::Reader::from_reader(input.as_bytes())
        .records()
        .map(|r| r.unwrap().iter().map(str::to_owned).collect())
        .collect()
}

#[tokio::test]
async fn portable_csv_round_trip_all_pages_sources_classification_and_exact_money() {
    let origin = Harness::new().await;
    let mut alice = origin.client("alice").await;
    let mut bob = origin.client("bob").await;
    bob.entry(None, "2026-11-01", "9", "expense").await;
    let first_source = alice.source("Same display name").await;
    let second_source = alice.source("Same display name").await;
    let owner: String = sqlx::query_scalar("SELECT id FROM users WHERE username='alice'")
        .fetch_one(&origin.pool)
        .await
        .unwrap();
    let mut ids = Vec::new();
    let mut tx = origin.pool.begin().await.unwrap();
    for i in 0..1005 {
        let id = uuid::Uuid::new_v4().to_string();
        let source = match i {
            0 => Some(&first_source),
            1 => Some(&second_source),
            _ => None,
        };
        let description = if i == 0 {
            "Merchant, \"Example\"\nSecond line".to_owned()
        } else if i == 2 || i == 3 {
            "Identical legitimate purchase".to_owned()
        } else {
            format!("Portable synthetic {i}")
        };
        sqlx::query("INSERT INTO transactions(id,user_id,source_id,date,description,amount_cents,origin) VALUES(?,?,?,?,?,?,?)")
            .bind(&id).bind(&owner).bind(source).bind(if i < 4 || i % 2 == 0 {"2026-11-04"}else{"2025-12-31"})
            .bind(description).bind(if i == 1 {i64::MAX}else{-1234_i64}).bind(if i == 1 {"csv"}else{"manual"}).execute(&mut *tx).await.unwrap();
        ids.push(id);
    }
    tx.commit().await.unwrap();
    let category = alice
        .call(
            "POST",
            "/api/classification",
            Some(json!({"kind":"category","name":"Dining","color":"sage"})),
        )
        .await
        .1;
    let label = alice
        .call(
            "POST",
            "/api/classification",
            Some(json!({"kind":"label","name":"Trip, \"Friends\"; 📚","color":"blue"})),
        )
        .await
        .1;
    assert_eq!(
        alice
            .call(
                "POST",
                "/api/transactions/classify",
                Some(json!({"ids":[ids[0]],"action":"set_category","category_id":category["id"]}))
            )
            .await
            .0,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        alice
            .call(
                "POST",
                "/api/transactions/classify",
                Some(json!({"ids":[ids[0]],"action":"add_labels","label_ids":[label["id"]]}))
            )
            .await
            .0,
        StatusCode::NO_CONTENT
    );
    let (status, csv) = alice.export_csv().await;
    assert_eq!(status, StatusCode::OK);
    let mut original = csv_records(&csv);
    assert_eq!(original.len(), 1005);
    assert!(original.iter().all(|r| r[2] != "Synthetic entry"));
    assert!(original.iter().any(|r| r[1] == "92233720368547758.07"));
    assert!(
        original
            .iter()
            .any(|r| r[2] == "Merchant, \"Example\"\nSecond line"
                && r[3] == "Dining"
                && r[4].contains("Friends"))
    );
    assert_eq!(
        original
            .iter()
            .filter(|r| r[2] == "Identical legitimate purchase")
            .count(),
        2
    );
    let destination = Harness::new().await;
    let mut restored = destination.client("alice").await;
    let existing_category = restored
        .call(
            "POST",
            "/api/classification",
            Some(json!({"kind":"category","name":"Dining","color":"clay"})),
        )
        .await
        .1;
    assert_eq!(
        restored
            .call(
                "PUT",
                &format!(
                    "/api/classification/{}",
                    existing_category["id"].as_str().unwrap()
                ),
                Some(json!({"name":"Dining","color":"clay","archived":true}))
            )
            .await
            .0,
        StatusCode::NO_CONTENT
    );
    let input = json!({"csv":csv,"filename":"coinz-entries.csv"});
    let (status, preview) = restored
        .call("POST", "/api/imports/restore/preview", Some(input.clone()))
        .await;
    assert_eq!(status, StatusCode::OK, "{preview}");
    assert_eq!(preview["rows"].as_array().unwrap().len(), 1005);
    assert!(
        preview["rows"]
            .as_array()
            .unwrap()
            .iter()
            .all(|r| r["status"] == "new")
    );
    let (status, outcome) = restored
        .call("POST", "/api/imports/restore/commit", Some(input.clone()))
        .await;
    assert_eq!(status, StatusCode::OK, "{outcome}");
    assert_eq!(outcome["added"], 1005);
    assert_eq!(outcome["income_cents"], i64::MAX.to_string());
    assert_eq!(
        restored.call("GET", "/api/classification", None).await.1["categories"][0]["archived"],
        true
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM import_records WHERE external_id<>''")
            .fetch_one(&destination.pool)
            .await
            .unwrap(),
        0
    );
    let (status, exported_again) = restored.export_csv().await;
    assert_eq!(status, StatusCode::OK);
    let mut round_trip = csv_records(&exported_again);
    original.sort();
    round_trip.sort();
    assert_eq!(original, round_trip);
    assert_eq!(
        restored
            .call("GET", "/api/sources", None)
            .await
            .1
            .as_array()
            .unwrap()
            .len(),
        2
    );
    let (status, repeated) = restored
        .call("POST", "/api/imports/restore/commit", Some(input.clone()))
        .await;
    assert_eq!(status, StatusCode::OK, "{repeated}");
    assert_eq!(repeated["added"], 0);
    assert_eq!(repeated["known"], 1005);
    // A fresh export with different row ordering also retains portable identity.
    assert_eq!(
        restored
            .call(
                "POST",
                "/api/imports/restore/commit",
                Some(json!({"csv":exported_again}))
            )
            .await
            .1["added"],
        0
    );
    let target: String =
        sqlx::query_scalar("SELECT transaction_id FROM portable_entry_refs WHERE reference=?")
            .bind(&ids[0])
            .fetch_one(&destination.pool)
            .await
            .unwrap();
    assert_eq!(
        restored
            .call(
                "PATCH",
                &format!("/api/transactions/{target}"),
                Some(json!({"field":"description","value":"Preserved local edit"}))
            )
            .await
            .0,
        StatusCode::NO_CONTENT
    );
    let (status, conflict) = restored
        .call("POST", "/api/imports/restore/commit", Some(input))
        .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{conflict}");
    assert_eq!(csv_records(&restored.export_csv().await.1).len(), 1005);
}

#[tokio::test]
async fn portable_csv_is_owned_atomic_and_uses_existing_duplicate_review() {
    let harness = Harness::new().await;
    let mut alice = harness.client("alice").await;
    let mut bob = harness.client("bob").await;
    let id = alice.entry(None, "2026-11-01", "12.34", "expense").await;
    let source = alice.source("Private to Alice").await;
    alice
        .call(
            "PATCH",
            &format!("/api/transactions/{id}"),
            Some(json!({"field":"source","value":source})),
        )
        .await;
    let csv = alice.export_csv().await.1;
    // A native snapshot may exceed the ordinary JSON extractor's 2 MiB default.
    let larger_csv = format!("{csv}{}", "\n".repeat(2 * 1024 * 1024));
    let (status, large_preview) = alice
        .call(
            "POST",
            "/api/imports/restore/preview",
            Some(json!({"csv":larger_csv})),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{large_preview}");
    assert_eq!(large_preview["rows"].as_array().unwrap().len(), 1);
    assert_eq!(
        alice
            .call(
                "POST",
                "/api/imports/preview",
                Some(json!({"csv":larger_csv}))
            )
            .await
            .0,
        StatusCode::PAYLOAD_TOO_LARGE
    );
    let guest = Client {
        app: harness.app.clone(),
        cookie: None,
        csrf: None,
    };
    assert_eq!(guest.export_csv().await.0, StatusCode::UNAUTHORIZED);
    assert_eq!(
        bob.send(
            "POST",
            "/api/imports/restore/commit",
            Some(json!({"csv":csv})),
            false,
            ORIGIN
        )
        .await
        .0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        alice
            .call(
                "POST",
                "/api/imports/restore/commit",
                Some(json!({"csv":csv}))
            )
            .await
            .1["known"],
        1
    );
    let (status, imported) = bob
        .call(
            "POST",
            "/api/imports/restore/commit",
            Some(json!({"csv":csv})),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{imported}");
    assert_eq!(imported["added"], 1);
    let bob_entries = bob.call("GET", "/api/entries", None).await.1;
    assert_ne!(bob_entries["entries"][0]["id"], id);
    assert_ne!(bob_entries["entries"][0]["source_id"], source);
    let mut rows = csv_records(&csv);
    rows[0][6] = uuid::Uuid::new_v4().to_string();
    let mut writer = csv::Writer::from_writer(Vec::new());
    writer
        .write_record(coinz::imports::portable::HEADERS)
        .unwrap();
    writer.write_record(&rows[0]).unwrap();
    let overlap = String::from_utf8(writer.into_inner().unwrap()).unwrap();
    let (status, preview) = bob
        .call(
            "POST",
            "/api/imports/restore/preview",
            Some(json!({"csv":overlap})),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(preview["rows"][0]["status"], "review");
    assert_eq!(
        bob.call(
            "POST",
            "/api/imports/restore/commit",
            Some(json!({"csv":overlap}))
        )
        .await
        .0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    let (status, matched) = bob.call("POST", "/api/imports/restore/commit", Some(json!({"csv":overlap,"decisions":[{"record":2,"action":"match","transaction_id":bob_entries["entries"][0]["id"]}]}))).await;
    assert_eq!(status, StatusCode::OK, "{matched}");
    assert_eq!(matched["matched"], 1);
    // Invalid selected rows roll back all new entries, vocabulary and sources.
    let mut writer = csv::Writer::from_writer(Vec::new());
    writer
        .write_record(coinz::imports::portable::HEADERS)
        .unwrap();
    rows[0][2] = "Atomic first".into();
    rows[0][3] = "Not created on failure".into();
    rows[0][5] = "New source".into();
    rows[0][6] = uuid::Uuid::new_v4().to_string();
    rows[0][7] = uuid::Uuid::new_v4().to_string();
    writer.write_record(&rows[0]).unwrap();
    rows[0][6] = uuid::Uuid::new_v4().to_string();
    rows[0][4] = "not a label array".into();
    writer.write_record(&rows[0]).unwrap();
    let invalid = String::from_utf8(writer.into_inner().unwrap()).unwrap();
    let sources_before = bob.call("GET", "/api/sources", None).await.1;
    assert_eq!(
        bob.call(
            "POST",
            "/api/imports/restore/commit",
            Some(json!({"csv":invalid}))
        )
        .await
        .0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    assert_eq!(
        bob.call("GET", "/api/sources", None).await.1,
        sources_before
    );
    assert_eq!(
        bob.call("GET", "/api/entries", None).await.1["entries"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(alice.export_csv().await.1, csv);
}

fn settings_fixture() -> Value {
    json!({
        "format":"coinz-settings","version":1,"setup_complete":true,
        "classifications":[
            {"id":"1d7e0230-fbad-4039-b5e6-183e553b4970","kind":"category","name":"Dining","color":"clay","archived":true},
            {"id":"2d7e0230-fbad-4039-b5e6-183e553b4970","kind":"label","name":"Trip","color":"blue","archived":false}
        ],
        "sources":[
            {"id":"3d7e0230-fbad-4039-b5e6-183e553b4970","name":"Same source name"},
            {"id":"4d7e0230-fbad-4039-b5e6-183e553b4970","name":"Same source name"}
        ],
        "profiles":[{"name":"Synthetic bank","layout":{"date":"Date","amount":"Amount","description":"Text","external_id":null,"delimiter":";","date_format":"DD.MM.YYYY","decimal":",","grouping":"."}}],
        "rules":[{"name":"Paused dining","operator":"contains","pattern":"Coffee","source_id":"3d7e0230-fbad-4039-b5e6-183e553b4970","category_id":"1d7e0230-fbad-4039-b5e6-183e553b4970","label_ids":["2d7e0230-fbad-4039-b5e6-183e553b4970"],"enabled":false,"pause_reason":"Target archived."},
        {"name":"No remaining actions","operator":"equals","pattern":"Old target","source_id":null,"category_id":null,"label_ids":[],"enabled":false,"pause_reason":"Target deleted."}],
        "budgets":[{"month":"2026-11","savings_cents":"12345","categories":[{"category_id":"1d7e0230-fbad-4039-b5e6-183e553b4970","amount_cents":"0"}],"income":[{"name":"Salary","amount_cents":"9223372036854775807","complete":false,"entry_refs":["5d7e0230-fbad-4039-b5e6-183e553b4970"]}]}]
    })
}

#[tokio::test]
async fn example_settings_restore_and_map_both_example_csvs() {
    let h = Harness::new().await;
    let mut alice = h.client("alice").await;
    let settings: Value =
        serde_json::from_str(include_str!("../../examples/imports/demo-settings.json")).unwrap();
    let (status, summary) = alice
        .call(
            "POST",
            "/api/settings/restore/preview",
            Some(settings.clone()),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{summary}");
    assert_eq!(
        summary,
        json!({"categories":5,"labels":4,"sources":1,"profiles":2,"rules":5,"budgets":2,"receipt_links":0})
    );
    assert_eq!(
        alice
            .call("POST", "/api/settings/restore/commit", Some(settings))
            .await
            .0,
        StatusCode::NO_CONTENT
    );
    let september = alice
        .call("GET", "/api/budgets/2026-09?as_of=2026-11-30", None)
        .await
        .1;
    let october = alice
        .call("GET", "/api/budgets/2026-10?as_of=2026-11-30", None)
        .await
        .1;
    let november = alice
        .call("GET", "/api/budgets/2026-11?as_of=2026-11-30", None)
        .await
        .1;
    assert_eq!(september["revision"], 0);
    assert_eq!(october["budget_total_cents"], "110000");
    assert_eq!(november["budget_total_cents"], "112500");
    assert_eq!(november["planned_income_cents"], "275000");
    assert!(
        november["categories"]
            .as_array()
            .unwrap()
            .iter()
            .any(|category| {
                category["category"]["name"] == "Eating out" && category["budget_cents"] == "0"
            })
    );
    let sources = alice.call("GET", "/api/sources", None).await.1;
    let profiles = alice.call("GET", "/api/imports/profiles", None).await.1;
    for (name, csv, count, description) in [
        (
            "Demo CSV",
            include_str!("../../examples/imports/demo.csv"),
            106,
            "SEPA CREDIT Studio North payroll / monthly salary",
        ),
        (
            "Demo composed description",
            include_str!("../../examples/imports/demo-mapping.csv"),
            2,
            "Morgenrot coffee — Flat white — Table 4",
        ),
    ] {
        let profile = profiles
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["name"] == name)
            .unwrap();
        let (status, preview) = alice.call("POST", "/api/imports/preview", Some(json!({"source_id":sources[0]["id"],"csv":csv,"profile_id":profile["id"],"profile_revision":profile["revision"],"selected_records":[]}))).await;
        assert_eq!(status, StatusCode::OK, "{preview}");
        assert_eq!(preview["rows"].as_array().unwrap().len(), count);
        assert_eq!(preview["rows"][0]["description"], description);
    }
}

#[tokio::test]
async fn settings_restore_round_trip_relationships_receipts_and_user_isolation() {
    let original = Harness::new().await;
    let mut alice = original.client("alice").await;
    let mut bob = original.client("bob").await;
    let fixture = settings_fixture();
    let (status, summary) = alice
        .call(
            "POST",
            "/api/settings/restore/preview",
            Some(fixture.clone()),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        summary,
        json!({"categories":1,"labels":1,"sources":2,"profiles":1,"rules":2,"budgets":1,"receipt_links":1})
    );
    assert_eq!(alice.call("GET", "/api/sources", None).await.1, json!([]));
    assert_eq!(
        alice
            .call(
                "POST",
                "/api/settings/restore/commit",
                Some(fixture.clone())
            )
            .await
            .0,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        bob.call("GET", "/api/exports/settings.json", None).await.1["sources"],
        json!([])
    );
    let (status, snapshot) = alice.call("GET", "/api/exports/settings.json", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(snapshot["sources"], fixture["sources"]);
    assert_eq!(snapshot["profiles"], fixture["profiles"]);
    assert_ne!(
        snapshot["classifications"][0]["id"],
        fixture["classifications"][0]["id"]
    );
    assert_eq!(snapshot["classifications"][0]["archived"], true);
    assert_eq!(snapshot["classifications"][0]["color"], "clay");
    assert_eq!(
        snapshot["budgets"][0]["income"][0]["entry_refs"],
        fixture["budgets"][0]["income"][0]["entry_refs"]
    );
    let plan = alice
        .call("GET", "/api/budgets/2026-11?as_of=2026-11-30", None)
        .await
        .1;
    assert_eq!(plan["income"][0]["unrestored_receipt_count"], 1);
    assert_eq!(
        alice
            .call(
                "PUT",
                "/api/budgets/2026-11",
                Some(json!({"revision":1,"savings":"0","categories":[],"income":[]}))
            )
            .await
            .0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    let csv = "date,amount,description,category,labels,source,entry_ref,source_ref,origin\n2026-11-03,42.01,Salary,Dining,\"[\"\"Trip\"\"]\",Same source name,5d7e0230-fbad-4039-b5e6-183e553b4970,3d7e0230-fbad-4039-b5e6-183e553b4970,manual\n";
    let request = json!({"csv":csv,"filename":"synthetic.csv"});
    assert_eq!(
        alice
            .call("POST", "/api/imports/restore/commit", Some(request))
            .await
            .0,
        StatusCode::OK
    );
    let plan = alice
        .call("GET", "/api/budgets/2026-11?as_of=2026-11-30", None)
        .await
        .1;
    assert_eq!(plan["income"][0]["unrestored_receipt_count"], 0);
    assert_eq!(plan["income"][0]["received_cents"], "4201");
    assert_eq!(plan["revision"], 2);
    let after = alice
        .call("GET", "/api/exports/settings.json", None)
        .await
        .1;
    assert_eq!(after, snapshot);
    let mut composed_layout = profile_layout();
    composed_layout["description_extra"] = json!(["Detail", "Reference"]);
    assert_eq!(
        alice
            .call(
                "POST",
                "/api/imports/profiles",
                Some(json!({"name":"Composed description", "layout":composed_layout}))
            )
            .await
            .0,
        StatusCode::CREATED
    );
    let after = alice
        .call("GET", "/api/exports/settings.json", None)
        .await
        .1;
    assert_eq!(after["version"], 1);
    assert_eq!(after["profiles"][0]["layout"], composed_layout);
    let (_, csv) = alice.export_csv().await;
    let destination = Harness::new().await;
    let mut fresh = destination.client("alice").await;
    assert_eq!(
        fresh
            .call("POST", "/api/settings/restore/commit", Some(after))
            .await
            .0,
        StatusCode::NO_CONTENT
    );
    let restored_profiles = fresh.call("GET", "/api/imports/profiles", None).await.1;
    assert_eq!(restored_profiles[0]["layout"], composed_layout);
    assert_eq!(
        restored_profiles[1]["layout"],
        fixture["profiles"][0]["layout"]
    );
    assert_eq!(
        fresh
            .call(
                "POST",
                "/api/imports/restore/commit",
                Some(json!({"csv":csv}))
            )
            .await
            .0,
        StatusCode::OK
    );
    let restored_plan = fresh
        .call("GET", "/api/budgets/2026-11?as_of=2026-11-30", None)
        .await
        .1;
    assert_eq!(restored_plan["income"][0]["received_cents"], "4201");
    assert_eq!(restored_plan["categories"][0]["budget_cents"], "0");
    assert_eq!(
        fresh
            .call("GET", "/api/sources", None)
            .await
            .1
            .as_array()
            .unwrap()
            .len(),
        2
    );
    let entries = fresh.call("GET", "/api/entries", None).await.1;
    assert_eq!(entries["entries"][0]["category"]["color"], "clay");
    assert_eq!(entries["entries"][0]["labels"][0]["name"], "Trip");
    let rules = fresh.call("GET", "/api/rules", None).await.1;
    assert_eq!(rules["rules"][1]["enabled"], false);
    assert_eq!(rules["rules"][1]["pause_reason"], "Target archived.");
}

#[tokio::test]
async fn settings_restore_rejects_invalid_stale_and_unauthorized_requests_atomically() {
    let harness = Harness::new().await;
    let mut alice = harness.client("alice").await;
    let mut anonymous = Client {
        app: harness.app.clone(),
        cookie: None,
        csrf: None,
    };
    assert_eq!(
        anonymous
            .call("GET", "/api/exports/settings.json", None)
            .await
            .0,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        alice
            .send(
                "POST",
                "/api/settings/restore/commit",
                Some(settings_fixture()),
                false,
                ORIGIN
            )
            .await
            .0,
        StatusCode::FORBIDDEN
    );
    let mut bad = Vec::new();
    let mut file = settings_fixture();
    file["version"] = json!(2);
    bad.push(file);
    let mut file = settings_fixture();
    file["budgets"][0]["income"][0]["amount_cents"] = json!("9223372036854775808");
    bad.push(file);
    let mut file = settings_fixture();
    file["rules"][0]["source_id"] = json!(uuid::Uuid::new_v4().to_string());
    bad.push(file);
    let mut file = settings_fixture();
    file["rules"][0]["enabled"] = json!(true);
    bad.push(file);
    let mut file = settings_fixture();
    let duplicate = file["classifications"][0].clone();
    file["classifications"]
        .as_array_mut()
        .unwrap()
        .push(duplicate);
    bad.push(file);
    let mut file = settings_fixture();
    let duplicate = file["budgets"][0]["income"][0].clone();
    file["budgets"][0]["income"]
        .as_array_mut()
        .unwrap()
        .push(duplicate);
    bad.push(file);
    for input in bad {
        for path in [
            "/api/settings/restore/preview",
            "/api/settings/restore/commit",
        ] {
            assert_eq!(
                alice.call("POST", path, Some(input.clone())).await.0,
                StatusCode::UNPROCESSABLE_ENTITY
            );
        }
        assert_eq!(
            alice
                .call("GET", "/api/exports/settings.json", None)
                .await
                .1["classifications"],
            json!([])
        );
    }
    let fixture = settings_fixture();
    assert_eq!(
        alice
            .call(
                "POST",
                "/api/settings/restore/preview",
                Some(fixture.clone())
            )
            .await
            .0,
        StatusCode::OK
    );
    alice.source("Created after preview").await;
    assert_eq!(
        alice
            .call("POST", "/api/settings/restore/commit", Some(fixture))
            .await
            .0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    assert_eq!(
        alice
            .call("GET", "/api/exports/settings.json", None)
            .await
            .1["profiles"],
        json!([])
    );
}

#[tokio::test]
async fn two_year_demo_restores_category_plans_and_annual_performance() {
    let h = Harness::new().await;
    let mut alice = h.client("alice").await;
    let mut bob = h.client("bob").await;
    let settings = serde_json::from_str(include_str!(
        "../../examples/imports/two-year-demo-settings.json"
    ))
    .unwrap();
    let (status, _) = alice
        .call("POST", "/api/settings/restore/commit", Some(settings))
        .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let csv = include_str!("../../examples/imports/two-year-demo.csv");
    let (status, restored) = alice
        .call(
            "POST",
            "/api/imports/restore/commit",
            Some(json!({"csv": csv})),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{restored}");
    assert_eq!(
        alice.call("GET", "/api/entries", None).await.1["totals"]["transaction_count"],
        500
    );

    for year in ["2025", "2026"] {
        let path = format!("/api/budgets/yearly/{year}");
        let (status, report) = alice.call("GET", &path, None).await;
        assert_eq!(status, StatusCode::OK, "{report}");
        let months = report.as_array().unwrap();
        assert_eq!(months.len(), 12);
        assert_eq!(
            months.iter().filter(|row| row["has_plan"] == true).count(),
            11
        );
        assert_eq!(months[11]["month"], format!("{year}-12"));
        assert_eq!(
            months[11]["target_cents"],
            if year == "2025" { "165000" } else { "173500" }
        );

        let (_, other_user) = bob.call("GET", &path, None).await;
        assert!(
            other_user
                .as_array()
                .unwrap()
                .iter()
                .all(|row| row["has_plan"] == false && row["outside_spending_cents"] == "0")
        );
    }
    let (_, annual) = alice.call("GET", "/api/budgets/yearly/2026", None).await;
    let (_, november) = alice
        .call("GET", "/api/budgets/2026-11?as_of=2026-11-30", None)
        .await;
    assert_eq!(
        annual[10]["outside_spending_cents"],
        november["unbudgeted_spending_cents"]
    );
    assert_eq!(annual[10]["target_cents"], november["budget_total_cents"]);
    assert_eq!(november["income"][0]["unrestored_receipt_count"], 0);
    assert_eq!(november["income"][0]["received_cents"], "275000");
    assert_eq!(annual[2]["has_plan"], false);
    assert_eq!(annual[2]["target_cents"], Value::Null);
    assert_ne!(annual[2]["outside_spending_cents"], "0");
    assert_eq!(
        alice.call("GET", "/api/budgets/yearly/0000", None).await.0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
}
