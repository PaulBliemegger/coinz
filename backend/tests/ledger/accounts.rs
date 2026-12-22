use super::*;
use coinz::accounts::{Action, preview};
use std::{
    io::Write,
    process::{Command, Stdio},
};

fn run(h: &Harness, args: &[&str], input: &str, success: bool) -> String {
    let mut child = Command::new(env!("CARGO_BIN_EXE_coinz"))
        .arg("--data-dir")
        .arg(h._directory.path())
        .args(args)
        .env("TOKIO_WORKER_THREADS", "2")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert_eq!(output.status.success(), success, "{output:?}");
    String::from_utf8(output.stdout).unwrap()
}

#[tokio::test]
async fn operator_can_reset_then_delete_only_the_confirmed_account() {
    let h = Harness::new().await;
    let mut alice = h.client("alice").await;
    assert_eq!(alice.currency("CHF").await, StatusCode::NO_CONTENT);
    let mut alice = alice.displaying("CHF");
    let mut other = h.client("alice").await;
    let mut bob = h.client("bob").await;
    bob.entry(None, "2026-03-01", "21", "expense").await;
    let untouched = backup::export(&mut bob).await;
    let source = alice.source("Card").await;
    import_ok(&mut alice, &source, SMALL_IMPORT_CSV, json!([])).await;
    let cat = classification_item(&mut alice, "category", "Food").await;
    let draft = json!({"revision":0,"savings":"3","categories":[{"category_id":cat,"amount":"90"}],"income":[]});
    assert_eq!(
        alice
            .call("PUT", "/api/budgets/2026-11", Some(draft))
            .await
            .0,
        StatusCode::OK
    );
    let initial = backup::export(&mut alice).await;
    assert_eq!(run(&h, &["list-users"], "", true), "alice\nbob\n");
    let summary = run(&h, &["reset-user", "ALICE"], "bob\n", false);
    for expected in [
        "Entries: 16",
        "Import batches: 1",
        "Budget months: 1",
        "backup",
        "Type alice",
    ] {
        assert!(summary.contains(expected), "{summary}");
    }
    assert!(!summary.contains("Card"));
    run(&h, &["delete-user", "alice"], "", false);
    assert_eq!(initial, backup::export(&mut alice).await);
    run(&h, &["reset-user", "alice"], "alice\n", true);
    for client in [&mut alice, &mut other] {
        assert_eq!(
            client.call("GET", "/api/entries", None).await.0,
            StatusCode::UNAUTHORIZED
        );
    }
    let mut fresh = h.client("alice").await;
    let empty = backup::export(&mut fresh).await;
    assert_eq!(empty["currency"], "EUR");
    assert_eq!(
        fresh.call("GET", "/api/session", None).await.1["user"]["currency_locked"],
        false
    );
    assert!(
        empty["data"]
            .as_object()
            .unwrap()
            .values()
            .all(|v| v.as_array().unwrap().is_empty())
    );
    let status = fresh.call("GET", "/api/onboarding", None).await.1;
    assert_eq!(status["step"], "appearance");
    assert_eq!(status["can_restore"], true);
    let source = fresh.source("Card").await;
    assert_eq!(
        import_ok(&mut fresh, &source, SMALL_IMPORT_CSV, json!([])).await["added"],
        16
    );
    run(&h, &["delete-user", "alice"], "alice\n", true);
    assert_eq!(run(&h, &["list-users"], "", true), "bob\n");
    run(&h, &["reset-user", "alice"], "alice\n", false);
    auth::create_user(&h.pool, "alice", PASSWORD).await.unwrap();
    assert_eq!(
        fresh.call("GET", "/api/entries", None).await.0,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(untouched, backup::export(&mut bob).await);
}

#[tokio::test]
async fn stale_previews_and_failed_final_deletes_preserve_data_and_sessions() {
    let h = Harness::new().await;
    let mut alice = h.client("alice").await;
    let id = alice.entry(None, "2026-03-01", "21", "expense").await;
    let pending = preview(&h.pool, "alice", Action::Reset).await.unwrap();
    assert_eq!(
        alice
            .call(
                "PATCH",
                &format!("/api/transactions/{id}"),
                Some(json!({"field":"description","value":"Edited"}))
            )
            .await
            .0,
        StatusCode::NO_CONTENT
    );
    let edited = backup::export(&mut alice).await;
    assert!(pending.confirm(&h.pool, "alice").await.is_err());
    sqlx::query(
        "CREATE TRIGGER stop_delete BEFORE DELETE ON users BEGIN SELECT RAISE(ABORT,'test'); END",
    )
    .execute(&h.pool)
    .await
    .unwrap();
    let pending = preview(&h.pool, "alice", Action::Delete).await.unwrap();
    assert!(pending.confirm(&h.pool, "alice").await.is_err());
    assert_eq!(edited, backup::export(&mut alice).await);
}
