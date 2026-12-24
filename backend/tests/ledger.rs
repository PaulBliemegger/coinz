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
        if method != "GET" && path.starts_with("/api/transactions/") {
            let mut revisions = json!({});
            for page in 1.. {
                let (_, rows) = self
                    .send(
                        "GET",
                        &format!("/api/entries?page_size=100&page={page}"),
                        None,
                        true,
                        ORIGIN,
                    )
                    .await;
                let Some(entries) = rows["entries"].as_array() else {
                    break;
                };
                for row in entries {
                    revisions[row["id"].as_str().unwrap()] = row["revision"].clone();
                }
                if page >= rows["pages"].as_u64().unwrap() {
                    break;
                }
            }
            return self
                .request(method, path, data, true, ORIGIN, Some(revisions))
                .await;
        }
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
        self.request(method, path, data, csrf, origin, None).await
    }
    async fn request(
        &mut self,
        method: &str,
        path: &str,
        data: Option<Value>,
        csrf: bool,
        origin: &str,
        revisions: Option<Value>,
    ) -> (StatusCode, Value) {
        let mut request = Request::builder()
            .method(method)
            .uri(path)
            .header("origin", origin);
        if let Some(revisions) = revisions {
            request = request.header("x-coinz-revisions", revisions.to_string());
        }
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

const SMALL_IMPORT_CSV: &str = include_str!("fixtures/import-regression.csv");
const SMALL_OVERLAP_CSV: &str = include_str!("fixtures/import-regression-overlap.csv");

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

fn profile_layout() -> Value {
    json!({"date":"Booking date", "amount":"Value", "description":"Name", "external_id":"ID", "delimiter":";", "date_format":"DD.MM.YYYY", "decimal":",", "grouping":"."})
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

fn classified_entry_input(label: &str) -> Value {
    json!({"description":"Synthetic classified entry","date":"2026-11-01","amount":"9","kind":"expense","label_ids":[label]})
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

#[path = "ledger/backup.rs"]
mod backup;

#[path = "ledger/treatments.rs"]
mod treatments;

#[path = "ledger/onboarding.rs"]
mod onboarding;

#[path = "ledger/auth.rs"]
mod sessions;

#[path = "ledger/entries.rs"]
mod entries;

#[path = "ledger/imports.rs"]
mod imports;

#[path = "ledger/history.rs"]
mod history;

#[path = "ledger/profiles.rs"]
mod profiles;

#[path = "ledger/budgets.rs"]
mod budgets;

#[path = "ledger/reports.rs"]
mod reports;

#[path = "ledger/classification.rs"]
mod classification;

#[path = "ledger/rules.rs"]
mod rules;

#[path = "ledger/portability.rs"]
mod portability;

#[path = "ledger/accounts.rs"]
mod accounts;

#[path = "ledger/currency.rs"]
mod currency;
