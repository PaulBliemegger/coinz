use super::*;
use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode},
    response::Response,
};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use std::io::Seek;
use tower::ServiceExt;

const USERNAME: &str = "synthetic-log-user";
const PASSWORD: &str = "synthetic-log-password";

async fn request(app: &Router, mut request: Request<Body>) -> Response {
    request
        .headers_mut()
        .insert("content-type", "application/json".parse().unwrap());
    app.clone().oneshot(request).await.unwrap()
}

async fn log_in(app: &Router) -> (String, String) {
    let response = request(
        app,
        Request::get("/api/session").body(Body::empty()).unwrap(),
    )
    .await;
    let cookie = session_cookie(&response);
    let body = response.into_body().collect().await.unwrap().to_bytes();
    let session: Value = serde_json::from_slice(&body).unwrap();
    let csrf = session["csrf_token"].as_str().unwrap().to_owned();
    let response = request(
        app,
        Request::post("/api/login")
            .header("cookie", &cookie)
            .header("x-csrf-token", &csrf)
            .body(Body::from(
                json!({"username": USERNAME, "password": PASSWORD}).to_string(),
            ))
            .unwrap(),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    (session_cookie(&response), csrf)
}

fn session_cookie(response: &Response) -> String {
    response.headers()["set-cookie"]
        .to_str()
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .to_owned()
}

#[tokio::test]
async fn request_logs_keep_only_safe_context_at_default_and_verbose_levels() {
    for (filter, verbose) in [(DEFAULT_LOG, false), ("trace", true)] {
        let mut output = tempfile::tempfile().unwrap();
        let subscriber = logging_subscriber(filter.into(), output.try_clone().unwrap());
        let _guard = tracing::subscriber::set_default(subscriber);
        tracing::trace!(target: "sqlx::query", "synthetic-dependency-secret");
        let directory = tempfile::tempdir().unwrap();
        let pool = db::connect(directory.path()).await.unwrap();
        auth::create_user(&pool, USERNAME, PASSWORD).await.unwrap();
        let app = coinz::app(
            pool.clone(),
            Config {
                origin: "http://coinz.test".into(),
                secure_cookie: false,
                static_dir: directory.path().into(),
            },
        )
        .await
        .unwrap();

        let health = request(
            &app,
            Request::get("/api/health?query=synthetic-query-secret")
                .body(Body::empty())
                .unwrap(),
        )
        .await;
        assert_eq!(health.status(), StatusCode::OK);
        let denied = request(
            &app,
            Request::post("/api/transactions")
                .body(Body::from("synthetic-financial-body"))
                .unwrap(),
        )
        .await;
        assert_eq!(denied.status(), StatusCode::FORBIDDEN);
        let (cookie, csrf) = log_in(&app).await;

        // Make one authenticated route fail on a disposable database.
        sqlx::query("ALTER TABLE transactions RENAME TO synthetic_database_secret")
            .execute(&pool)
            .await
            .unwrap();
        let failed = request(
            &app,
            Request::get("/api/transactions/synthetic-path-secret/provenance")
                .header("cookie", &cookie)
                .header("x-csrf-token", &csrf)
                .header("authorization", "Bearer synthetic-auth-secret")
                .body(Body::empty())
                .unwrap(),
        )
        .await;
        assert_eq!(failed.status(), StatusCode::INTERNAL_SERVER_ERROR);

        output.rewind().unwrap();
        let mut logs = String::new();
        output.read_to_string(&mut logs).unwrap();
        assert_eq!(
            logs.lines().filter(|line| line.contains("ERROR")).count(),
            1
        );
        let error = logs.lines().find(|line| line.contains("ERROR")).unwrap();
        for field in [
            "HTTP request failed",
            "method=\"GET\"",
            "route=\"/api/transactions/{id}/provenance\"",
            "status=500",
            "elapsed_ms=",
            "error_category=\"database\"",
        ] {
            assert!(error.contains(field), "missing {field}: {error}");
        }
        assert_eq!(
            logs.contains("DEBUG") && logs.contains("/api/health"),
            verbose
        );
        assert_eq!(logs.contains("status=403"), verbose);
        assert_eq!(logs.lines().count(), if verbose { 5 } else { 1 });
        for secret in [
            USERNAME,
            PASSWORD,
            cookie.split_once('=').unwrap().1,
            &csrf,
            "synthetic-query-secret",
            "synthetic-path-secret",
            "synthetic-auth-secret",
            "synthetic-financial-body",
            "synthetic_database_secret",
            "synthetic-dependency-secret",
        ] {
            assert!(!logs.contains(secret), "leaked {secret}: {logs}");
        }
    }
}
