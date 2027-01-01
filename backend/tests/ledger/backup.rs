use super::*;
const EXPORT: &str = "/api/exports/backup.json";
const PREVIEW: &str = "/api/backup/preview";
const RESTORE: &str = "/api/backup/restore";

pub(super) async fn export(client: &mut Client) -> Value {
    let (status, value) = client.call("GET", EXPORT, None).await;
    assert_eq!(status, StatusCode::OK, "{value}");
    value
}
pub(super) async fn preview(client: &mut Client, backup: &Value) -> Value {
    let (status, value) = client
        .call("POST", PREVIEW, Some(json!({"file":backup.to_string()})))
        .await;
    assert_eq!(status, StatusCode::OK, "{value}");
    json!({"file":backup.to_string(),"token":value["token"],"confirm_replace":true})
}

#[tokio::test]
async fn backup_replaces_only_the_destination_and_retains_import_and_budget_links() {
    let h = Harness::new().await;
    let mut alice = h.client("alice").await;
    let mut bob = h.client("bob").await;
    let source = alice.source("Card").await;
    import_ok(&mut alice, &source, SMALL_IMPORT_CSV, json!([])).await;
    let category = classification_item(&mut alice, "category", "Meals").await;
    let label = classification_item(&mut alice, "label", "Trip").await;
    label_rule(&mut alice, "Coffee", &category, &[&label], Some(&source)).await;
    let id = alice.call("GET", "/api/entries", None).await.1["entries"][0]["id"].clone();
    classify(
        &mut alice,
        json!({"ids":[id],"action":"set_category","category_id":category}),
    )
    .await;
    let salary = alice.entry(None, "2026-11-02", "1000", "income").await;
    let draft = json!({"revision":0,"savings":"300","categories":[{"category_id":category,"amount":"90"}],"income":[{"id":null,"name":"Salary","amount":"1000","complete":false,"transaction_ids":[salary]}]});
    assert_eq!(
        alice
            .call("PUT", "/api/budgets/2026-11", Some(draft))
            .await
            .0,
        StatusCode::OK
    );
    alice
        .entry(None, "2025-03-01", "90071992547409.93", "expense")
        .await;
    let backup = export(&mut alice).await;
    let serialized = backup.to_string();
    for secret in ["alice", "password_hash", "session", "user_id", "csrf"] {
        assert!(!serialized.contains(secret))
    }
    assert!(serialized.contains("-9007199254740993"));
    bob.entry(None, "2026-01-01", "44", "expense").await;
    let original = export(&mut bob).await;
    let input = preview(&mut bob, &backup).await;
    assert_eq!(export(&mut bob).await, original);
    assert_eq!(
        bob.send("POST", RESTORE, Some(input.clone()), false, ORIGIN)
            .await
            .0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        alice.call("POST", RESTORE, Some(input.clone())).await.0,
        StatusCode::CONFLICT
    );
    let response = bob.call("POST", RESTORE, Some(input)).await;
    assert_eq!(response.0, StatusCode::NO_CONTENT, "{response:?}");
    assert_eq!(export(&mut alice).await, backup);
    let restored = export(&mut bob).await;
    let data = &restored["data"];
    assert_eq!(data["transactions"].as_array().unwrap().len(), 18);
    assert_eq!(
        data["income_receipts"][0]["expected_id"],
        data["expected_income"][0]["id"]
    );
    assert_eq!(
        data["income_receipts"][0]["transaction_id"],
        data["transactions"][16]["id"]
    );
    assert_eq!(
        data["entry_categories"][0]["category_id"],
        data["category_budgets"][0]["category_id"]
    );
    assert_eq!(
        data["transactions"][17]["amount_cents"],
        "-9007199254740993"
    );
    let batch = data["import_batches"][0]["id"].as_str().unwrap();
    let review = bob
        .call("GET", &format!("/api/imports/history/{batch}"), None)
        .await
        .1;
    assert_eq!(review["edited"], 1, "{review}");
    let card = data["transaction_sources"][0]["id"].as_str().unwrap();
    assert_eq!(data["label_rules"][0]["source_id"], card);
    assert_eq!(
        data["label_rule_labels"][0]["rule_id"],
        data["label_rules"][0]["id"]
    );
    assert_ne!(card, source);
    let repeat = import_ok(&mut bob, card, SMALL_IMPORT_CSV, json!([])).await;
    assert_eq!(repeat["known"], 16);
    assert_eq!(repeat["added"], 0);
    alice.entry(None, "2026-05-01", "200", "expense").await;
    let input = preview(&mut alice, &backup).await;
    assert_eq!(
        alice.call("POST", RESTORE, Some(input)).await.0,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        export(&mut alice).await["data"]["transactions"]
            .as_array()
            .unwrap()
            .len(),
        18
    );
}

#[tokio::test]
async fn backup_rejects_stale_unconfirmed_and_invalid_replacements_and_rolls_back() {
    let h = Harness::new().await;
    let mut alice = h.client("alice").await;
    let mut bob = h.client("bob").await;
    let mut guest = alice.clone();
    guest.cookie = None;
    assert_eq!(
        guest.call("GET", EXPORT, None).await.0,
        StatusCode::UNAUTHORIZED
    );
    let card = alice.source("Wallet").await;
    alice
        .entry(Some(&card), "2026-12-01", "12", "expense")
        .await;
    let backup = export(&mut alice).await;
    let foreign = bob.source("Other").await;
    let mut input = preview(&mut bob, &backup).await;
    input["confirm_replace"] = json!(false);
    assert_eq!(
        bob.call("POST", RESTORE, Some(input.clone())).await.0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    input["confirm_replace"] = json!(true);
    bob.entry(None, "2026-02-05", "20", "income").await;
    assert_eq!(
        bob.call("POST", RESTORE, Some(input)).await.0,
        StatusCode::CONFLICT
    );
    let before = export(&mut bob).await;
    for (path, value) in [
        ("/version", json!(2)),
        ("/data/transactions/0/source_id", json!(foreign)),
        ("/data/transactions/0/date", json!("2026-02-30")),
        ("/data/transactions/0/amount_cents", json!("1.25")),
        ("/data/import_records", Value::Null),
    ] {
        let mut bad = backup.clone();
        *bad.pointer_mut(path).unwrap() = value;
        assert_eq!(
            bob.call("POST", PREVIEW, Some(json!({"file":bad.to_string()})))
                .await
                .0,
            StatusCode::UNPROCESSABLE_ENTITY
        );
    }
    let input = preview(&mut bob, &backup).await;
    sqlx::query("CREATE TRIGGER fail_restore BEFORE INSERT ON transactions BEGIN SELECT RAISE(ABORT,'synthetic failure'); END").execute(&h.pool).await.unwrap();
    assert!(!bob.call("POST", RESTORE, Some(input)).await.0.is_success());
    assert_eq!(export(&mut bob).await, before);
}

#[tokio::test]
async fn backup_preserves_corrected_evidence_and_invalidates_open_plans() {
    let h = Harness::new().await;
    let mut alice = h.client("alice").await;
    let profile = alice
        .call(
            "POST",
            "/api/imports/profiles",
            Some(json!({"name":"Bank","layout":profile_layout()})),
        )
        .await
        .1;
    let draft = json!({"csv":"Booking date;Value;Name;ID\n03.11.2026;-1,23;;a\n","profile_id":profile["id"],"profile_revision":1,"descriptions":{"2":"Fixed"}});
    assert_eq!(
        alice
            .call("POST", "/api/imports/commit", Some(draft))
            .await
            .1["added"],
        1
    );
    let path = "/api/budgets/2026-11";
    let mut plan = json!({"revision":0,"categories":[],"income":[],"savings":"22"});
    assert_eq!(
        alice.call("PUT", path, Some(plan.clone())).await.0,
        StatusCode::OK
    );
    let backup = export(&mut alice).await;
    assert_eq!(backup["data"]["import_records"][0]["description"], "");
    let mut bad = backup.clone();
    bad["data"]["import_batch_entries"][0]["revision"] = json!("42");
    let duplicate = backup
        .to_string()
        .replacen("\"data\":{", "\"data\":{\"transactions\":[],", 1);
    for file in [bad.to_string(), duplicate] {
        assert_eq!(
            alice
                .call("POST", PREVIEW, Some(json!({"file":file})))
                .await
                .0,
            StatusCode::UNPROCESSABLE_ENTITY
        );
    }
    let input = preview(&mut alice, &backup).await;
    assert_eq!(
        alice.call("POST", RESTORE, Some(input)).await.0,
        StatusCode::NO_CONTENT
    );
    plan["revision"] = json!(1);
    plan["savings"] = json!("99");
    assert!(!alice.call("PUT", path, Some(plan)).await.0.is_success());
    let restored = export(&mut alice).await;
    assert_eq!(
        restored["data"]["budget_months"][0]["savings_cents"],
        "2200"
    );
    assert_eq!(restored["data"]["transactions"][0]["description"], "Fixed");
}

#[tokio::test]
async fn portable_references_remain_backuppable() {
    let h = Harness::new().await;
    let mut alice = h.client("alice").await;
    let mut bob = h.client("bob").await;
    let entry = "aaaaaaaa-1111-1111-1111-111111111111";
    let source = "bbbbbbbb-1111-1111-1111-111111111111";
    let csv = format!(
        "date,amount,description,category,labels,source,entry_ref,source_ref,origin,currency\n2026-01-03,-5,One,,[],Bank,{entry},{source},manual,EUR"
    );
    for id in [entry, source] {
        for bad in [id.replace('-', ""), id.to_uppercase()] {
            let input = json!({"csv":csv.replace(id,&bad)});
            assert_eq!(
                alice
                    .call("POST", "/api/imports/restore/preview", Some(input.clone()))
                    .await
                    .1["rows"][0]["status"],
                "invalid"
            );
            assert_eq!(
                alice
                    .call("POST", "/api/imports/restore/commit", Some(input))
                    .await
                    .0,
                StatusCode::UNPROCESSABLE_ENTITY
            );
        }
    }
    assert_eq!(
        alice
            .call(
                "POST",
                "/api/imports/restore/commit",
                Some(json!({"csv":csv}))
            )
            .await
            .0,
        StatusCode::OK
    );
    let backup = export(&mut alice).await;
    let body = preview(&mut bob, &backup).await;
    assert_eq!(
        bob.call("POST", RESTORE, Some(body)).await.0,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        bob.call(
            "POST",
            "/api/imports/restore/preview",
            Some(json!({"csv":csv}))
        )
        .await
        .1["rows"][0]["status"],
        "known"
    );
}

#[tokio::test]
async fn label_colours_round_trip_in_settings_and_full_backup() {
    let h = Harness::new().await;
    let mut alice = h.client("alice").await;
    let mut bob = h.client("bob").await;
    let legacy = classification_item(&mut alice, "label", "Legacy").await;
    let (status, new) = alice
        .call(
            "POST",
            "/api/classification",
            Some(json!({"kind":"label","name":"Market","color":"teal"})),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{new}");
    assert_eq!(
        alice
            .call(
                "PUT",
                &format!("/api/classification/{}", new["id"].as_str().unwrap()),
                Some(json!({"name":"Market","color":"copper","archived":false}))
            )
            .await
            .0,
        StatusCode::NO_CONTENT
    );
    let entry = alice.entry(None, "2026-11-01", "18", "expense").await;
    classify(
        &mut alice,
        json!({"ids":[entry],"action":"add_labels","label_ids":[legacy,new["id"]]}),
    )
    .await;
    let (status, settings) = alice.call("GET", "/api/exports/settings.json", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(settings["version"], 1);
    let expected = ["blue", "copper"];
    let colours = |items: &Value| {
        items
            .as_array()
            .unwrap()
            .iter()
            .map(|label| label["color"].as_str().unwrap().to_owned())
            .collect::<Vec<_>>()
    };
    assert_eq!(colours(&settings["classifications"]), expected);
    assert_eq!(
        bob.call(
            "POST",
            "/api/settings/restore/preview",
            Some(settings.clone())
        )
        .await
        .0,
        StatusCode::OK
    );
    assert_eq!(
        bob.call("POST", "/api/settings/restore/commit", Some(settings))
            .await
            .0,
        StatusCode::NO_CONTENT
    );
    let restored = bob.call("GET", "/api/exports/settings.json", None).await.1;
    assert_eq!(colours(&restored["classifications"]), expected);

    let snapshot = export(&mut alice).await;
    let input = preview(&mut bob, &snapshot).await;
    assert_eq!(
        bob.call("POST", RESTORE, Some(input)).await.0,
        StatusCode::NO_CONTENT
    );
    let restored = bob.call("GET", "/api/entries", None).await.1;
    assert_eq!(colours(&restored["entries"][0]["labels"]), expected);
}
