use super::*;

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
async fn categorise_checks_ownership_eligibility_and_exact_undo_revisions() {
    let h = Harness::new().await;
    let mut alice = h.client("alice").await;
    let mut bob = h.client("bob").await;
    let cat = classification_item(&mut alice, "category", "Food").await;
    let a = alice.entry(None, "2026-03-01", "4", "expense").await;
    let b = alice.entry(None, "2026-03-02", "5", "expense").await;
    let other = bob.entry(None, "2026-03-02", "5", "expense").await;
    let path = "/api/transactions/categorise";
    let sort = json!({"ids":[a,b],"category_id":cat});
    assert_eq!(
        alice
            .call(
                "POST",
                path,
                Some(json!({"ids":[a,other],"category_id":cat}))
            )
            .await
            .0,
        StatusCode::NOT_FOUND
    );
    let read = "/api/entries?unsorted=true&page_size=1";
    assert_eq!(alice.call("GET", read, None).await.1["unsorted_count"], 2);
    let (status, saved) = alice.call("POST", path, Some(sort.clone())).await;
    let revisions = saved["revisions"].clone();
    assert_eq!(saved["draft"]["support"], 2);
    assert_eq!(status, StatusCode::OK);
    assert_ne!(alice.call("POST", path, Some(sort)).await.0, StatusCode::OK);
    let undo = json!({"ids":[a,b],"action":"set_category","category_id":null});
    let edit = json!({"field":"description","value":"New choice"});
    assert_eq!(
        alice
            .call("PATCH", &format!("/api/transactions/{b}"), Some(edit))
            .await
            .0,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        alice
            .request(
                "POST",
                "/api/transactions/classify",
                Some(undo),
                true,
                ORIGIN,
                Some(revisions)
            )
            .await
            .0,
        StatusCode::CONFLICT
    );
    assert_eq!(alice.call("GET", read, None).await.1["unsorted_count"], 0);
}

#[tokio::test]
async fn categorise_mixed_history_prevents_stale_group_choice() {
    let h = Harness::new().await;
    let mut alice = h.client("alice").await;
    let food = classification_item(&mut alice, "category", "Food").await;
    let other = classification_item(&mut alice, "category", "Other").await;
    let a = alice.entry(None, "2026-03-01", "1", "expense").await;
    let b = alice.entry(None, "2026-03-02", "2", "expense").await;
    let c = alice.entry(None, "2026-03-03", "3", "expense").await;
    let d = alice.entry(None, "2026-03-04", "4", "expense").await;
    classify(
        &mut alice,
        json!({"ids":[a],"action":"set_category","category_id":food}),
    )
    .await;
    let path = "/api/entries?unsorted=true&evidence=true";
    let advice = alice.call("GET", path, None).await.1["entries"][0]["advice"].clone();
    let stale = json!({"ids":[c],"category_id":food,"intent":"suggestion"});
    assert_eq!(
        alice
            .call("POST", "/api/transactions/categorise", Some(stale))
            .await
            .0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    assert_eq!(advice["support"], 1);
    assert!(advice["category_id"].is_null());
    classify(
        &mut alice,
        json!({"ids":[b],"action":"set_category","category_id":other}),
    )
    .await;
    for ids in [json!([c]), json!([c, d])] {
        let attempt = json!({"ids":ids,"category_id":food});
        assert_eq!(
            alice
                .call("POST", "/api/transactions/categorise", Some(attempt))
                .await
                .0,
            StatusCode::UNPROCESSABLE_ENTITY
        );
    }
    let page = alice.call("GET", path, None).await.1;
    assert_eq!(page["unsorted_count"], 2);
    assert_eq!(page["entries"][0]["advice"]["conflict"], true);

    let manual = json!({"ids":[c],"category_id":food,"intent":"manual"});
    assert_eq!(
        alice
            .call("POST", "/api/transactions/categorise", Some(manual))
            .await
            .0,
        StatusCode::OK
    );
}

#[tokio::test]
async fn focus_labels_are_atomic_and_frequency_is_private() {
    let h = Harness::new().await;
    let mut alice = h.client("alice").await;
    let mut bob = h.client("bob").await;
    let cat = classification_item(&mut alice, "category", "Travel").await;
    let original = classification_item(&mut alice, "label", "Weekend").await;
    let extra = classification_item(&mut alice, "label", "Trip").await;
    let second = classification_item(&mut alice, "label", "Friends").await;
    let foreign = classification_item(&mut bob, "label", "Trip").await;
    let a = alice.entry(None, "2026-03-01", "4", "expense").await;
    let b = alice.entry(None, "2026-03-02", "5", "expense").await;
    bob.entry(None, "2026-03-01", "4", "expense").await;
    let change = "/api/transactions/classify";
    let sort = "/api/transactions/categorise";
    let read = "/api/entries?unsorted=true&evidence=true";
    let initial = json!({"ids":[a],"action":"add_labels","label_ids":[original]});
    assert_eq!(
        alice.call("POST", change, Some(initial)).await.0,
        StatusCode::NO_CONTENT
    );
    let before = alice.call("GET", read, None).await.1;
    for data in [
        json!({"ids":[a,b],"category_id":cat,"add_label_ids":[extra]}),
        json!({"ids":[a],"category_id":cat,"add_label_ids":[extra,foreign]}),
        json!({"ids":[a],"category_id":cat,"add_label_ids":[extra,original]}),
        json!({"ids":[a],"category_id":cat,"add_label_ids":[extra,extra]}),
        json!({"ids":[a],"category_id":cat,"add_label_id":original}),
    ] {
        assert!(!alice.call("POST", sort, Some(data)).await.0.is_success());
        assert_eq!(alice.call("GET", read, None).await.1, before);
    }
    let data = json!({"ids":[a],"category_id":cat,"add_label_ids":[extra,second]});
    let (status, result) = alice.call("POST", sort, Some(data.clone())).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(result["added_label_ids"], json!([extra, second]));
    let sorted = alice.call("GET", "/api/entries", None).await.1;
    let entry = &sorted["entries"][1];
    assert_eq!(entry["category"]["id"], cat);
    assert_eq!(entry["labels"].as_array().unwrap().len(), 3);
    assert_eq!(result["revisions"][&a], entry["revision"]);
    assert_eq!(
        alice.call("GET", read, None).await.1["category_frequency"][&cat],
        1
    );
    assert_eq!(
        bob.call("GET", read, None).await.1["category_frequency"],
        json!({})
    );
    let invalid_undo =
        json!({"ids":[a],"action":"undo_category","added_label_ids":[extra,foreign]});
    assert_eq!(
        alice.call("POST", change, Some(invalid_undo)).await.0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(alice.call("GET", "/api/entries", None).await.1, sorted);
    let undo =
        json!({"ids":[a],"action":"undo_category","added_label_ids":result["added_label_ids"]});
    assert_eq!(
        alice
            .request(
                "POST",
                change,
                Some(undo.clone()),
                true,
                ORIGIN,
                Some(result["revisions"].clone())
            )
            .await
            .0,
        StatusCode::NO_CONTENT
    );
    let entries = alice.call("GET", read, None).await.1;
    let labels = &entries["entries"][1]["labels"];
    assert_eq!(labels.as_array().unwrap().len(), 1);
    assert_eq!(labels[0]["id"], original);
    let stale = json!({&a: before["entries"][1]["revision"]});
    assert_eq!(
        alice
            .request("POST", sort, Some(data.clone()), true, ORIGIN, Some(stale))
            .await
            .0,
        StatusCode::CONFLICT
    );
    assert_eq!(alice.call("GET", read, None).await.1, entries);
    let (status, saved) = alice.call("POST", sort, Some(data)).await;
    assert_eq!(status, StatusCode::OK);
    let edit = json!({"field":"description","value":"Other tab"});
    alice
        .call("PATCH", &format!("/api/transactions/{a}"), Some(edit))
        .await;
    assert_eq!(
        alice
            .request(
                "POST",
                change,
                Some(undo),
                true,
                ORIGIN,
                Some(saved["revisions"].clone())
            )
            .await
            .0,
        StatusCode::CONFLICT
    );
    let latest = alice.call("GET", "/api/entries", None).await.1;
    assert_eq!(latest["entries"][1]["description"], "Other tab");
    assert_eq!(latest["entries"][1]["category"]["id"], cat);
    assert_eq!(latest["entries"][1]["labels"], entry["labels"]);
}
