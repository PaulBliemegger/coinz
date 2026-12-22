use super::*;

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

#[tokio::test]
async fn example_settings_restore_and_map_both_example_csvs() {
    let h = Harness::new().await;
    let mut alice = h.client("alice").await;
    let settings: Value =
        serde_json::from_str(include_str!("../../../examples/imports/demo-settings.json")).unwrap();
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
            include_str!("../../../examples/imports/demo.csv"),
            106,
            "SEPA CREDIT Studio North payroll / monthly salary",
        ),
        (
            "Demo composed description",
            include_str!("../../../examples/imports/demo-mapping.csv"),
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
    let (status, restored) = alice
        .call("POST", "/api/imports/restore/commit", Some(request.clone()))
        .await;
    assert_eq!(status, StatusCode::OK);
    let path = format!(
        "/api/imports/history/{}",
        restored["batch_id"].as_str().unwrap()
    );
    let review = alice.call("GET", &path, None).await.1;
    assert_eq!(review["removable"], 0);
    assert_eq!(review["edited_entries"][0]["receipt"], true);
    let removed = alice
        .call(
            "POST",
            &format!("{path}/remove"),
            Some(json!({"token":review["token"],"selected_edited_ids":[]})),
        )
        .await
        .1;
    assert_eq!(removed["removed"], 0);
    let repeat = alice
        .call("POST", "/api/imports/restore/commit", Some(request))
        .await
        .1;
    assert_eq!(repeat["known"], 1);
    let plan = alice
        .call("GET", "/api/budgets/2026-11?as_of=2026-11-30", None)
        .await
        .1;
    assert_eq!(plan["income"][0]["unrestored_receipt_count"], 0);
    assert_eq!(plan["income"][0]["received_cents"], "4201");
    assert_eq!(
        plan["income"][0]["pending_cents"],
        (i64::MAX - 4201).to_string()
    );
    assert_eq!(
        plan["income"][0]["transaction_ids"][0],
        review["edited_entries"][0]["id"]
    );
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
    let mut reserved = settings_fixture();
    let category = reserved["classifications"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|item| item["kind"] == "category")
        .unwrap();
    category["name"] = json!(" UnCategorized ");
    bad.push(reserved);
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
        "../../../examples/imports/two-year-demo-settings.json"
    ))
    .unwrap();
    let (status, _) = alice
        .call("POST", "/api/settings/restore/commit", Some(settings))
        .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let csv = include_str!("../../../examples/imports/two-year-demo.csv");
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

// Captured from the synthetic settings round trip at 281dd86, after adding
// the composed-description profile. Neither export had a currency field.
#[tokio::test]
async fn restores_281dd86_settings_and_entry_assignments_into_fresh_eur_account() {
    let mut settings: Value =
        serde_json::from_str(include_str!("../fixtures/281dd86/settings.json")).unwrap();
    let csv = include_str!("../fixtures/281dd86/entries.csv");
    let destination = Harness::new().await;
    let mut client = destination.client("alice").await;
    for (path, body, expected) in [
        (
            "/api/settings/restore/preview",
            settings.clone(),
            StatusCode::OK,
        ),
        (
            "/api/settings/restore/commit",
            settings.clone(),
            StatusCode::NO_CONTENT,
        ),
        (
            "/api/imports/restore/preview",
            json!({"csv":csv}),
            StatusCode::OK,
        ),
        (
            "/api/imports/restore/commit",
            json!({"csv":csv}),
            StatusCode::OK,
        ),
    ] {
        let (status, result) = client.call("POST", path, Some(body)).await;
        assert_eq!(status, expected, "{path}: {result}");
    }

    // Reconcile only the newly allocated classification IDs. Rule and budget
    // targets must point to the same items that the entry actually uses.
    let entries = client.call("GET", "/api/entries", None).await.1;
    let entry = &entries["entries"][0];
    let category = &entry["category"]["id"];
    let label = &entry["labels"][0]["id"];
    settings["currency"] = json!("EUR");
    settings["classifications"][0]["id"] = category.clone();
    settings["classifications"][1]["id"] = label.clone();
    settings["rules"][1]["category_id"] = category.clone();
    settings["rules"][1]["label_ids"][0] = label.clone();
    settings["budgets"][0]["categories"][0]["category_id"] = category.clone();
    assert_eq!(
        client
            .call("GET", "/api/exports/settings.json", None)
            .await
            .1,
        settings
    );
    let mut expected = csv_records(csv);
    expected[0].push("EUR".into());
    assert_eq!(csv_records(&client.export_csv().await.1), expected);
    let plan = client
        .call("GET", "/api/budgets/2026-11?as_of=2026-11-30", None)
        .await
        .1;
    assert_eq!(plan["income"][0]["received_cents"], "4201");
    assert_eq!(plan["income"][0]["unrestored_receipt_count"], 0);
}
