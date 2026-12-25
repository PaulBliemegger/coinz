use super::*;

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

#[tokio::test]
async fn source_specific_transfer_review_accepts_only_explicit_additions_and_preserves_classification()
 {
    let h = Harness::new().await;
    let mut alice = h.client("alice").await;
    let mut bob = h.client("bob").await;
    let source = alice.source("Card").await;
    let category = classification_item(&mut alice, "category", "Trips").await;
    let definition = json!({"name":"Holiday","operator":"contains","pattern":"Holiday Space","source_id":source,"category_id":category,"mark_transfer":true,"enabled":true});
    let (status, rule) = alice.call("POST", "/api/rules", Some(definition)).await;
    assert_eq!(status, StatusCode::CREATED, "{rule}");
    let description = json!({"description":"Move to Holiday Space"});
    for client in [&mut alice, &mut bob] {
        assert_eq!(
            client
                .call("POST", "/api/rules/suggest", Some(description.clone()))
                .await
                .1["mark_transfer"],
            false
        );
    }
    let csv = "date,description,amount,external_id\n2026-03-01,Move to Holiday Space,-150,a\n2026-03-02,From Holiday Space,150,b\n2026-03-03,Ordinary payment,-150,c\n2026-03-04,Interest,5,d\n";
    let mut input = import_input(&source, csv, json!([]));
    let preview = alice
        .call("POST", "/api/imports/preview", Some(input.clone()))
        .await
        .1;
    let suggested = &preview["rows"][0]["rule_suggestions"];
    assert_eq!(suggested["matched_rules"][0]["mark_transfer"], true);
    assert_eq!(suggested["mark_transfer"], true);
    input["rules_revision"] = preview["rules_revision"].clone();
    input["classifications"] = json!({"2":{"category_id":category,"mark_transfer":true},"3":{"category_id":category,"mark_transfer":true},"4":{"mark_transfer":true}});
    assert_eq!(
        alice
            .call("POST", "/api/imports/commit", Some(input.clone()))
            .await
            .0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    input["classifications"]
        .as_object_mut()
        .unwrap()
        .remove("4");
    let (status, receipt) = alice.call("POST", "/api/imports/commit", Some(input)).await;
    assert_eq!(status, StatusCode::OK, "{receipt}");
    assert_eq!(receipt["income_cents"], "500");
    assert_eq!(receipt["spending_cents"], "15000");
    let batch = format!(
        "/api/imports/history/{}",
        receipt["batch_id"].as_str().unwrap()
    );
    assert_eq!(alice.call("GET", &batch, None).await.1["edited"], 0);
    assert_eq!(
        import_ok(&mut alice, &source, csv, json!([])).await["known"],
        4
    );
    let next = "date,description,amount,external_id\n2026-04-01,Move to Holiday Space,-500,e\n2026-04-02,Holiday Space,200,f\n";
    let mut input = import_input(&source, next, json!([]));
    input["rules_revision"] = preview["rules_revision"].clone();
    input["classifications"] = json!({"2":{"category_id":category,"mark_transfer":false}});
    let receipt = alice
        .call("POST", "/api/imports/commit", Some(input))
        .await
        .1;
    assert_eq!(receipt["spending_cents"], "50000");
    assert_eq!(receipt["income_cents"], "20000");
    let entries = alice.call("GET", "/api/entries", None).await.1;
    assert_eq!(entries["entries"][1]["category"]["id"], category);
    let draft = json!({"revision":0,"categories":[],"savings":"0","income":[{"name":"Receipt","amount":"200","complete":false,"transaction_ids":[entries["entries"][0]["id"]]}]});
    assert_eq!(
        alice
            .call("PUT", "/api/budgets/2026-04", Some(draft))
            .await
            .0,
        StatusCode::OK
    );
    let apply = format!("/api/rules/{}/apply", rule["id"].as_str().unwrap());
    let path = format!("{apply}-preview");
    assert_eq!(bob.call("GET", &path, None).await.0, StatusCode::NOT_FOUND);
    let review = alice.call("GET", &path, None).await.1;
    assert_eq!(review["affected_entries"], 1, "{review}");
    assert_eq!(review["transfers"]["already_correct"], 2);
    assert_eq!(review["transfers"]["blocked"], 1);
    assert_eq!(review["transfers"]["spending_delta_cents"], "-50000");
    classify(
        &mut alice,
        json!({"ids":[entries["entries"][1]["id"]],"action":"set_category","category_id":null}),
    )
    .await;
    assert_eq!(
        alice
            .call("POST", &apply, Some(json!({"token":review["token"]})))
            .await
            .0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    let review = alice.call("GET", &path, None).await.1;
    assert_eq!(
        alice
            .call("POST", &apply, Some(json!({"token":review["token"]})))
            .await
            .0,
        StatusCode::NO_CONTENT
    );
    let entries = alice.call("GET", "/api/entries", None).await.1;
    assert_eq!(entries["entries"][0]["is_transfer"], false);
    assert_eq!(entries["entries"][1]["is_transfer"], true);
    assert_eq!(entries["entries"][1]["category"]["id"], category);
    assert_eq!(
        import_ok(&mut alice, &source, next, json!([])).await["known"],
        2
    );
}

#[tokio::test]
async fn transfer_only_rule_survives_settings_and_account_restore_with_legacy_defaults() {
    let h = Harness::new().await;
    let mut alice = h.client("alice").await;
    let mut bob = h.client("bob").await;
    let definition = json!({"name":"My transfers","operator":"contains","pattern":"Holiday Space","mark_transfer":true,"enabled":true});
    assert_eq!(
        alice.call("POST", "/api/rules", Some(definition)).await.0,
        StatusCode::CREATED
    );
    let settings = alice
        .call("GET", "/api/exports/settings.json", None)
        .await
        .1;
    assert_eq!(
        bob.call("POST", "/api/settings/restore/commit", Some(settings))
            .await
            .0,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        bob.call("GET", "/api/rules", None).await.1["rules"][0]["mark_transfer"],
        true
    );
    let mut file = backup::export(&mut alice).await;
    let input = backup::preview(&mut bob, &file).await;
    assert_eq!(
        bob.call("POST", "/api/backup/restore", Some(input)).await.0,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        bob.call("GET", "/api/rules", None).await.1["rules"][0]["mark_transfer"],
        true
    );
    let old = &mut file["data"]["label_rules"][0];
    old.as_object_mut().unwrap().remove("mark_transfer");
    old["enabled"] = json!("0");
    let input = backup::preview(&mut bob, &file).await;
    assert_eq!(
        bob.call("POST", "/api/backup/restore", Some(input)).await.0,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        bob.call("GET", "/api/rules", None).await.1["rules"][0]["mark_transfer"],
        false
    );
}
