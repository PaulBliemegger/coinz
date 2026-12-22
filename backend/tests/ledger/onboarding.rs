use super::*;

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
