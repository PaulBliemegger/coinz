use super::*;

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
async fn password_reset_invalidates_only_target_sessions_and_preserves_entries() {
    let h = Harness::new().await;
    let mut alice = h.client("alice").await;
    let mut second = h.client("alice").await;
    let mut bob = h.client("bob").await;
    let id = alice.entry(None, "2026-03-01", "21", "expense").await;
    assert!(
        auth::reset_password(&h.pool, "alice", "short")
            .await
            .is_err()
    );
    assert_eq!(
        alice.call("GET", "/api/entries", None).await.0,
        StatusCode::OK
    );
    let next = "replacement-synthetic-password";
    auth::reset_password(&h.pool, "ALICE", next).await.unwrap();
    for client in [&mut alice, &mut second] {
        assert_eq!(
            client.call("GET", "/api/entries", None).await.0,
            StatusCode::UNAUTHORIZED
        );
        let session = client.call("GET", "/api/session", None).await;
        assert_eq!(session.0, StatusCode::OK);
        assert!(session.1["user"].is_null());
    }
    assert_eq!(
        bob.call("GET", "/api/session", None).await.1["user"]["username"],
        "bob"
    );
    for (password, expected) in [(PASSWORD, StatusCode::UNAUTHORIZED), (next, StatusCode::OK)] {
        assert_eq!(
            alice
                .call(
                    "POST",
                    "/api/login",
                    Some(json!({"username":"alice","password":password}))
                )
                .await
                .0,
            expected
        );
    }
    assert_eq!(
        alice.call("GET", "/api/entries", None).await.1["entries"][0]["id"],
        id
    );
}

#[tokio::test]
async fn stale_tab_cannot_read_or_download_another_session() {
    let h = Harness::new().await;
    let alice = h.client("alice").await;
    let bob = h.client("bob").await;
    for path in [
        "/api/session",
        "/api/entries",
        "/api/exports/entries.csv",
        "/api/exports/settings.json",
        "/api/exports/backup.json",
    ] {
        let request = Request::builder()
            .uri(path)
            .header("cookie", bob.cookie.as_ref().unwrap())
            .header("x-coinz-session", alice.csrf.as_ref().unwrap())
            .header("x-coinz-currency", "EUR")
            .body(Body::empty())
            .unwrap();
        assert_eq!(
            h.app.clone().oneshot(request).await.unwrap().status(),
            StatusCode::UNAUTHORIZED
        );
    }
}
