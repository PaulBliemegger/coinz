//! Local synthetic accounts. This example is never linked into the coinz binary.
use axum::{Router, body::Body, http::Request};
use coinz::{Config, auth, db};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use std::{
    fs::{self, File},
    path::Path,
};
use tower::ServiceExt;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;
const PASSWORD: &str = "coinz-demo-only";
const BIND: &str = "127.0.0.1:4173";
const ORIGIN: &str = "http://127.0.0.1:4173";
const DB: &str = "coinz.sqlite3";

fn config() -> Config {
    Config {
        origin: ORIGIN.into(),
        secure_cookie: false,
        static_dir: "frontend/build".into(),
    }
}

// Exercise the same session, settings restore and CSV validation as the browser,
// without sending credentials to an already-running server.
#[derive(Default)]
struct Session {
    cookie: String,
    csrf: String,
}

impl Session {
    async fn call(&mut self, app: &Router, path: &str, data: Option<Value>) -> Result<Value> {
        let mut request = Request::builder()
            .uri(path)
            .header("origin", ORIGIN)
            .header("cookie", &self.cookie)
            .header("x-csrf-token", &self.csrf);
        let body = if let Some(data) = data {
            request = request
                .method("POST")
                .header("content-type", "application/json");
            Body::from(data.to_string())
        } else {
            Body::empty()
        };
        let response = app.clone().oneshot(request.body(body)?).await?;
        if let Some(cookie) = response.headers().get("set-cookie") {
            self.cookie = cookie
                .to_str()?
                .split(';')
                .next()
                .unwrap_or_default()
                .into();
        }
        let status = response.status();
        let bytes = response.into_body().collect().await?.to_bytes();
        if !status.is_success() {
            return Err(format!("Demo fixture failed at {path} ({status})").into());
        }
        let value: Value = if bytes.is_empty() {
            Value::Null
        } else {
            serde_json::from_slice(&bytes)?
        };
        if let Some(token) = value["csrf_token"].as_str() {
            self.csrf = token.into();
        }
        Ok(value)
    }

    async fn login(app: &Router, username: &str) -> Result<Self> {
        let mut session = Self::default();
        session.call(app, "/api/session", None).await?;
        session
            .call(
                app,
                "/api/login",
                Some(json!({"username": username,"password":PASSWORD})),
            )
            .await?;
        Ok(session)
    }
}

async fn seed(directory: &Path) -> Result<()> {
    let pool = db::connect(directory).await?;
    let app = coinz::app(pool.clone(), config()).await?;
    for username in ["blank", "ready", "rules", "inbox", "history"] {
        auth::create_user(&pool, username, PASSWORD).await?;
        if username == "blank" {
            continue;
        }
        let mut session = Session::login(&app, username).await?;
        let mut settings: Value = serde_json::from_str(if username == "history" {
            include_str!("../../examples/imports/two-year-demo-settings.json")
        } else {
            include_str!("../../examples/imports/demo-settings.json")
        })?;
        if username != "history" {
            settings["budgets"] = json!([]);
            if username != "rules" {
                settings["rules"] = json!([]);
            }
        }
        session
            .call(&app, "/api/settings/restore/commit", Some(settings))
            .await?;
        session
            .call(&app, "/api/onboarding", Some(json!({"action":"finish"})))
            .await?;
        match username {
            "history" => {
                session
                    .call(
                        &app,
                        "/api/imports/restore/commit",
                        Some(json!({
                            "csv":include_str!("../../examples/imports/two-year-demo.csv")
                        })),
                    )
                    .await?;
            }
            "inbox" => {
                let sources = session.call(&app, "/api/sources", None).await?;
                session
                    .call(
                        &app,
                        "/api/imports/commit",
                        Some(json!({
                            "source_id":sources[0]["id"], "filename":"demo.csv",
                            "csv":include_str!("../../examples/imports/demo.csv")
                        })),
                    )
                    .await?;
            }
            _ => {}
        }
        session.call(&app, "/api/logout", Some(json!({}))).await?;
    }
    drop(app);
    sqlx::query("PRAGMA wal_checkpoint(TRUNCATE)")
        .execute(&pool)
        .await?;
    pool.close().await;
    Ok(())
}

fn regular_file(path: &Path) -> Result<bool> {
    let metadata = match path.symlink_metadata() {
        Ok(metadata) => metadata,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(e) => return Err(e.into()),
    };
    #[cfg(unix)]
    if std::os::unix::fs::MetadataExt::nlink(&metadata) != 1 {
        return Err("Refusing a multiply linked demo file.".into());
    }
    if !metadata.is_file() {
        return Err("Refusing a symlink or non-file in the demo database.".into());
    }
    Ok(true)
}

async fn prepare(directory: &Path, reset: bool) -> Result<File> {
    let marker = directory.join("demo-v1.lock");
    let lock = match fs::create_dir(directory) {
        Ok(()) => File::create_new(marker)?,
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
            if !directory.symlink_metadata()?.is_dir() || !regular_file(&marker)? {
                return Err("Refusing to use an unmarked or linked demo directory.".into());
            }
            File::options().read(true).write(true).open(marker)?
        }
        Err(e) => return Err(e.into()),
    };
    lock.try_lock()
        .map_err(|_| "Stop the running demo before starting or resetting it.")?;
    let db = directory.join(DB);
    let sidecars = [
        "coinz.sqlite3-wal",
        "coinz.sqlite3-shm",
        "coinz.sqlite3-journal",
    ];
    for name in sidecars {
        regular_file(&directory.join(name))?;
    }
    if !regular_file(&db)? || reset {
        // Keep the previous database until the entire replacement has succeeded.
        let staging = tempfile::tempdir_in(directory)?;
        seed(staging.path()).await?;
        for name in sidecars {
            let path = directory.join(name);
            if path.try_exists()? {
                fs::remove_file(path)?;
            }
        }
        fs::rename(staging.path().join(DB), db)?;
    }
    Ok(lock)
}

#[tokio::main]
async fn main() -> Result<()> {
    let reset = match std::env::args().nth(1).as_deref() {
        Some("reset") => true,
        None => false,
        _ => return Err("Use make demo or make demo-reset.".into()),
    };
    let directory = Path::new(".coinz-demo");
    let _lock = prepare(directory, reset).await?;
    if reset {
        println!("Synthetic accounts restored. Start with make demo.");
        return Ok(());
    }
    let app = coinz::app(db::connect(directory).await?, config()).await?;
    let listener = tokio::net::TcpListener::bind(BIND).await?;
    println!(
        "Coinz demo at {ORIGIN}  |  Password for all accounts: {PASSWORD}
  blank     First login and onboarding
  ready     Empty Ledger, ready to import
  rules     Same setup with five rules
  inbox     106 entries to categorise
  history   500 entries and 22 monthly plans
CSVs: examples/imports/  |  Ctrl-C to stop, then make demo-reset to start over."
    );
    axum::serve(listener, app)
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn refuses_unmarked_directories_and_links() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let file = temp.path().join(DB);
        fs::write(&file, "sentinel")?;
        assert!(prepare(temp.path(), true).await.is_err());
        #[cfg(unix)]
        {
            let demo = temp.path().join("demo");
            fs::create_dir(&demo)?;
            File::create_new(demo.join("demo-v1.lock"))?;
            std::os::unix::fs::symlink(&file, demo.join(DB))?;
            assert!(prepare(&demo, true).await.is_err());
            fs::remove_file(demo.join(DB))?;
            fs::hard_link(&file, demo.join(DB))?;
            assert!(prepare(&demo, false).await.is_err());
            let link = temp.path().join("alias");
            std::os::unix::fs::symlink(&demo, &link)?;
            assert!(prepare(&link, true).await.is_err());
        }
        assert_eq!(fs::read_to_string(file)?, "sentinel");
        Ok(())
    }

    #[tokio::test]
    async fn demo_persists_until_reset_and_refuses_a_live_reset() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let directory = temp.path().join("demo");
        let lock = prepare(&directory, false).await?;
        assert!(prepare(&directory, true).await.is_err());
        let pool = db::connect(&directory).await?;
        let app = coinz::app(pool.clone(), config()).await?;
        for (name, total) in [
            ("blank", 0),
            ("ready", 0),
            ("rules", 0),
            ("inbox", 106),
            ("history", 500),
        ] {
            let mut session = Session::login(&app, name).await?;
            let setup = session.call(&app, "/api/onboarding", None).await?;
            assert_eq!(
                setup["step"],
                if name == "blank" {
                    "appearance"
                } else {
                    "complete"
                }
            );
            let ledger = session.call(&app, "/api/entries", None).await?;
            assert_eq!(ledger["totals"]["transaction_count"], total, "{name}");
            if name == "inbox" {
                assert_eq!(ledger["unsorted_count"], 106);
            }
            if matches!(name, "ready" | "rules" | "inbox") {
                let sources = session.call(&app, "/api/sources", None).await?;
                let csv = if name == "inbox" {
                    include_str!("../../examples/imports/demo-overlap.csv")
                } else {
                    include_str!("../../examples/imports/quick.csv")
                };
                let data = json!({"csv":csv,"source_id":sources[0]["id"]});
                let preview = session
                    .call(&app, "/api/imports/preview", Some(data.clone()))
                    .await?;
                let rows = preview["rows"].as_array().unwrap();
                if name == "inbox" {
                    assert_eq!(rows.iter().filter(|r| r["status"] == "known").count(), 3);
                } else {
                    assert_eq!(rows.len(), 7);
                    assert_eq!(
                        rows.iter()
                            .filter(|r| r["rule_suggestions"]["category_id"].is_string())
                            .count(),
                        if name == "rules" { 3 } else { 0 }
                    );
                }
                if name == "ready" {
                    session
                        .call(&app, "/api/imports/commit", Some(data))
                        .await?;
                }
            }
        }
        drop(app);
        pool.close().await;
        drop(lock);
        for (reset, expected) in [(false, 7), (true, 0)] {
            let _lock = prepare(&directory, reset).await?;
            let pool = db::connect(&directory).await?;
            let count:i64=sqlx::query_scalar("SELECT COUNT(*) FROM transactions t JOIN users u ON t.user_id=u.id WHERE u.username='ready'").fetch_one(&pool).await?;
            assert_eq!(count, expected);
            pool.close().await;
        }
        Ok(())
    }
}
