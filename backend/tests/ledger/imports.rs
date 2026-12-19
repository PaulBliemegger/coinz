use super::*;

#[tokio::test]
async fn expanded_demo_imports_rules_reports_repeats_and_overlap() {
    let h = Harness::new().await;
    let mut alice = h.client("alice").await;
    let mut bob = h.client("bob").await;
    let source = alice.source("Expanded synthetic demo").await;
    let food = classification_item(&mut alice, "category", "Eating out").await;
    let optional = classification_item(&mut alice, "label", "Discretionary").await;
    label_rule(&mut alice, "Coffee demo", &food, &[&optional], None).await;
    let demo = include_str!("../../../examples/imports/demo.csv");
    let overlap = include_str!("../../../examples/imports/demo-overlap.csv");
    let mut input = import_input(&source, demo, json!([]));
    let (status, preview) = alice
        .call("POST", "/api/imports/preview", Some(input.clone()))
        .await;
    assert_eq!(status, StatusCode::OK, "{preview}");
    assert_eq!(preview["rows"].as_array().unwrap().len(), 106);
    assert!(
        preview["rows"]
            .as_array()
            .unwrap()
            .iter()
            .all(|r| r["status"] == "new")
    );
    let (status, without_ids) = alice
        .call(
            "POST",
            "/api/imports/preview",
            Some(json!({
                "source_id": source,
                "csv": demo,
                "layout": {
                    "date": "date", "description": "description", "amount": "amount",
                    "delimiter": ",", "date_format": "YYYY-MM-DD", "decimal": ".", "grouping": ""
                }
            })),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{without_ids}");
    let reviews: Vec<_> = without_ids["rows"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|row| row["status"] == "review")
        .collect();
    assert_eq!(reviews.len(), 3);
    for (row, other_record) in reviews.into_iter().zip([12, 49, 83]) {
        assert!(row["description"].as_str().unwrap().ends_with("Flat white"));
        assert_eq!(
            row["duplicate_reasons"],
            json!([{"kind": "same_file_fields", "other_record": other_record}])
        );
    }
    input["rules_revision"] = preview["rules_revision"].clone();
    let (status, committed) = alice
        .call("POST", "/api/imports/commit", Some(input.clone()))
        .await;
    assert_eq!(status, StatusCode::OK, "{committed}");
    assert_eq!(committed["added"], 106);
    for (month, count, income, spending) in [
        ("2026-09", 37, "240000", "191433"),
        ("2026-10", 34, "240000", "170448"),
        ("2026-11", 35, "258500", "159688"),
    ] {
        let (status, report) = alice
            .call("GET", &format!("/api/dashboard?month={month}"), None)
            .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(report["monthly"]["transaction_count"], count);
        assert_eq!(report["monthly"]["income_cents"], income);
        assert_eq!(report["monthly"]["spending_cents"], spending);
        let coffee = report["spending_categories"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["category"]["id"] == food)
            .unwrap();
        assert_eq!(coffee["entry_count"], 3);
        assert_eq!(coffee["spending_cents"], "1380");
    }
    let coffees = alice
        .call(
            "GET",
            "/api/entries?start=2026-11-07&end=2026-11-07&q=Flat%20white",
            None,
        )
        .await
        .1;
    assert_eq!(coffees["totals"]["transaction_count"], 2);
    assert_eq!(coffees["totals"]["spending_cents"], "760");
    assert!(
        coffees["entries"]
            .as_array()
            .unwrap()
            .iter()
            .all(|r| r["labels"][0]["id"] == optional)
    );
    assert_eq!(
        alice
            .call("POST", "/api/imports/commit", Some(input))
            .await
            .1["known"],
        106
    );
    let result = import_ok(&mut alice, &source, overlap, json!([])).await;
    assert_eq!(result["added"], 1);
    assert_eq!(result["known"], 3);
    assert_eq!(
        alice
            .call("GET", "/api/dashboard?month=2026-11", None)
            .await
            .1["monthly"]["spending_cents"],
        "161288"
    );
    assert_eq!(
        bob.call("GET", "/api/dashboard?month=2026-11", None)
            .await
            .1["spending_categories"],
        json!([])
    );
}

#[tokio::test]
async fn imports_preview_repeat_overlap_and_preserve_edits_and_deletions() {
    let h = Harness::new().await;
    let mut alice = h.client("alice").await;
    let source = alice.source("Example import stream").await;
    let (status, preview) = alice
        .call(
            "POST",
            "/api/imports/preview",
            Some(import_input(&source, SMALL_IMPORT_CSV, json!([]))),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{preview}");
    assert_eq!(preview["rows"].as_array().unwrap().len(), 16);
    assert!(
        preview["rows"]
            .as_array()
            .unwrap()
            .iter()
            .all(|r| r["status"] == "new")
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM transactions")
            .fetch_one(&h.pool)
            .await
            .unwrap(),
        0
    );
    assert_eq!(
        import_ok(&mut alice, &source, SMALL_IMPORT_CSV, json!([])).await["added"],
        16
    );
    for (month, spending, net) in [
        ("2026-10", "96024", "143976"),
        ("2026-11", "106379", "133621"),
    ] {
        let summary = alice
            .call("GET", &format!("/api/summary?month={month}"), None)
            .await
            .1;
        assert_eq!(summary["income_cents"], "240000");
        assert_eq!(summary["spending_cents"], spending);
        assert_eq!(summary["net_cents"], net);
        assert_eq!(summary["transaction_count"], 8);
    }
    let repeated = import_ok(&mut alice, &source, SMALL_IMPORT_CSV, json!([])).await;
    assert_eq!(repeated["added"], 0);
    assert_eq!(repeated["known"], 16);
    let overlap = import_ok(&mut alice, &source, SMALL_OVERLAP_CSV, json!([])).await;
    assert_eq!(overlap["added"], 1);
    assert_eq!(overlap["known"], 3);
    let summary = alice
        .call("GET", "/api/summary?month=2026-11", None)
        .await
        .1;
    assert_eq!(summary["spending_cents"], "107979");
    assert_eq!(summary["net_cents"], "132021");
    // Edits retain provenance; deletion releases the bank row for reimport.
    let rows = alice
        .call("GET", "/api/transactions?month=2026-11", None)
        .await
        .1;
    let edited = rows
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["description"] == "Example cinema")
        .unwrap();
    let edited_id = edited["id"].as_str().unwrap();
    assert_eq!(alice.call("PUT", &format!("/api/transactions/{edited_id}"), Some(json!({"source_id":null,"date":"2026-11-29","description":"My edited note","amount":"18","kind":"expense"}))).await.0, StatusCode::NO_CONTENT);
    let deleted = rows
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["description"] == "Example restaurant")
        .unwrap()["id"]
        .as_str()
        .unwrap();
    assert_eq!(
        alice
            .call("DELETE", &format!("/api/transactions/{deleted}"), None)
            .await
            .0,
        StatusCode::NO_CONTENT
    );
    let changed_file = format!("{}\n", SMALL_OVERLAP_CSV.replace('\n', "\r\n"));
    let result = import_ok(&mut alice, &source, &changed_file, json!([])).await;
    assert_eq!(result["added"], 1);
    assert_eq!(result["known"], 3);
    assert_eq!(
        alice
            .call("GET", "/api/transactions?month=2026-11", None)
            .await
            .1
            .as_array()
            .unwrap()
            .iter()
            .filter(|r| r["description"] == "My edited note")
            .count(),
        1
    );
}

#[tokio::test]
async fn import_review_matching_conflicts_and_invalid_rows_are_atomic() {
    let h = Harness::new().await;
    let mut alice = h.client("alice").await;
    let source = alice.source("Review example").await;
    let manual = alice.entry(None, "2026-11-01", "3.50", "expense").await;
    let csv = "date,description,amount,external_id\n2026-11-01,Synthetic entry,-3.50,\n";
    let input = import_input(&source, csv, json!([]));
    let preview = alice
        .call("POST", "/api/imports/preview", Some(input.clone()))
        .await
        .1;
    assert_eq!(preview["rows"][0]["status"], "review");
    assert_eq!(preview["rows"][0]["candidates"][0]["id"], manual);
    assert_eq!(
        preview["rows"][0]["duplicate_reasons"],
        json!([{"kind":"recorded_entry"}])
    );
    let pair = format!("{csv}2026-11-01,Synthetic entry,-3.50,\n");
    let (status, preview) = alice
        .call(
            "POST",
            "/api/imports/preview",
            Some(import_input(&source, &pair, json!([]))),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        preview["rows"][1]["duplicate_reasons"],
        json!([{"kind":"same_file_fields","other_record":2},{"kind":"recorded_entry"}])
    );
    assert_eq!(
        alice
            .call("POST", "/api/imports/commit", Some(input))
            .await
            .0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    let matched = import_ok(
        &mut alice,
        &source,
        csv,
        json!([{"record":2,"action":"match","transaction_id":manual}]),
    )
    .await;
    assert_eq!(matched["matched"], 1);
    let rows = alice
        .call("GET", "/api/transactions?month=2026-11", None)
        .await
        .1;
    assert_eq!(rows.as_array().unwrap().len(), 1);
    assert!(rows[0]["source_id"].is_null());
    assert_eq!(
        import_ok(&mut alice, &source, csv, json!([])).await["known"],
        1
    );
    // An overlapping ID-less export requires a decision, even after editing the entry.
    let moved_source = alice.source("Reassigned source").await;
    assert_eq!(alice.call("PUT", &format!("/api/transactions/{manual}"), Some(json!({
        "source_id":moved_source,"date":"2026-11-03","description":"Edited after import","amount":"4.50","kind":"expense"
    }))).await.0, StatusCode::NO_CONTENT);
    let overlap = format!("{csv}2026-11-02,New expense,-2.00,stable-new\n");
    let preview = alice
        .call(
            "POST",
            "/api/imports/preview",
            Some(import_input(&source, &overlap, json!([]))),
        )
        .await
        .1;
    assert_eq!(preview["rows"][0]["status"], "review");
    assert_eq!(preview["rows"][0]["candidates"][0]["id"], manual);
    assert_eq!(
        import_ok(
            &mut alice,
            &source,
            &overlap,
            json!([{"record":2,"action":"keep"}])
        )
        .await["added"],
        2
    );
    let conflict = "date,description,amount,external_id\n2026-11-03,First row,-1.00,first\n2026-11-02,New expense,-3.00,stable-new\n";
    let (status, preview) = alice
        .call(
            "POST",
            "/api/imports/preview",
            Some(import_input(&source, conflict, json!([]))),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(preview["rows"][1]["status"], "conflict");
    assert_eq!(
        preview["rows"][1]["duplicate_reasons"],
        json!([{"kind":"recorded_id_conflict"}])
    );
    assert_eq!(
        alice
            .call(
                "POST",
                "/api/imports/commit",
                Some(import_input(&source, conflict, json!([])))
            )
            .await
            .0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM transactions WHERE description='First row'"
        )
        .fetch_one(&h.pool)
        .await
        .unwrap(),
        0
    );
    assert_eq!(
        import_ok(
            &mut alice,
            &source,
            conflict,
            json!([{"record":3,"action":"skip"}])
        )
        .await["skipped"],
        1
    );
    let invalid = "date,description,amount,external_id\n2026-11-03,Must roll back,-2.00,rollback\n2026-02-30,Bad,2.999,bad\n";
    assert_eq!(
        alice
            .call(
                "POST",
                "/api/imports/commit",
                Some(import_input(&source, invalid, json!([])))
            )
            .await
            .0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM transactions WHERE description='Must roll back'"
        )
        .fetch_one(&h.pool)
        .await
        .unwrap(),
        0
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM import_records WHERE external_id='rollback'"
        )
        .fetch_one(&h.pool)
        .await
        .unwrap(),
        0
    );
    // Repeated external IDs within one file cannot silently merge.
    let repeated_ids =
        "date,description,amount,external_id\n2026-11-03,One,-1,repeat\n2026-11-03,Two,-2,repeat\n";
    let preview = alice
        .call(
            "POST",
            "/api/imports/preview",
            Some(import_input(&source, repeated_ids, json!([]))),
        )
        .await
        .1;
    assert_eq!(preview["rows"][1]["status"], "conflict");
    let repeated_reason = json!([{"kind":"same_file_id","other_record":2}]);
    assert_eq!(preview["rows"][1]["duplicate_reasons"], repeated_reason);
    let (status, without_source) = alice
        .call(
            "POST",
            "/api/imports/preview",
            Some(json!({"csv":repeated_ids})),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(without_source["rows"][1]["status"], "review");
    assert_eq!(
        without_source["rows"][1]["duplicate_reasons"],
        repeated_reason
    );
    assert_eq!(
        import_ok(
            &mut alice,
            &source,
            repeated_ids,
            json!([{"record":3,"action":"skip"}])
        )
        .await["added"],
        1
    );
}

#[tokio::test]
async fn imports_enforce_source_match_ownership_csrf_limits_and_concurrent_idempotence() {
    let h = Harness::new().await;
    let mut alice = h.client("alice").await;
    let mut bob = h.client("bob").await;
    let source = alice.source("Private synthetic stream").await;
    let bob_source = bob.source("Bob stream").await;
    for endpoint in ["preview", "commit"] {
        let path = format!("/api/imports/{endpoint}");
        assert_eq!(
            bob.call(
                "POST",
                &path,
                Some(import_input(&source, SMALL_IMPORT_CSV, json!([])))
            )
            .await
            .0,
            StatusCode::NOT_FOUND
        );
        assert_eq!(
            alice
                .send(
                    "POST",
                    &path,
                    Some(import_input(&source, SMALL_IMPORT_CSV, json!([]))),
                    false,
                    ORIGIN
                )
                .await
                .0,
            StatusCode::FORBIDDEN
        );
    }
    let foreign = bob.entry(None, "2026-11-01", "3.50", "expense").await;
    let csv = "date,description,amount,external_id\n2026-11-01,Synthetic entry,-3.50,match\n";
    assert_eq!(
        alice
            .call(
                "POST",
                "/api/imports/commit",
                Some(import_input(
                    &source,
                    csv,
                    json!([{"record":2,"action":"match","transaction_id":foreign}])
                ))
            )
            .await
            .0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM import_records")
            .fetch_one(&h.pool)
            .await
            .unwrap(),
        0
    );
    let mut parallel = alice.clone();
    let a = import_input(&source, SMALL_IMPORT_CSV, json!([]));
    let b = a.clone();
    let (first, second) = tokio::join!(
        alice.call("POST", "/api/imports/commit", Some(a)),
        parallel.call("POST", "/api/imports/commit", Some(b))
    );
    assert_eq!(first.0, StatusCode::OK, "{}", first.1);
    assert_eq!(second.0, StatusCode::OK, "{}", second.1);
    assert_eq!(
        first.1["added"].as_u64().unwrap() + second.1["added"].as_u64().unwrap(),
        16
    );
    let bob_preview = bob
        .call(
            "POST",
            "/api/imports/preview",
            Some(import_input(&bob_source, SMALL_IMPORT_CSV, json!([]))),
        )
        .await
        .1;
    assert!(
        bob_preview["rows"]
            .as_array()
            .unwrap()
            .iter()
            .all(|r| r["status"] == "new")
    );
    let another_source = alice.source("Separate stream").await;
    assert_eq!(
        import_ok(&mut alice, &another_source, SMALL_IMPORT_CSV, json!([])).await["added"],
        16
    );
    // Valid JSON larger than the ledger's 16 KiB limit reaches the importer.
    let many_rows = format!(
        "date,description,amount,external_id\n{}",
        (0..600)
            .map(|i| format!("2026-11-01,Example purchase {i},-1,id-{i}\n"))
            .collect::<String>()
    );
    assert_eq!(
        alice
            .call(
                "POST",
                "/api/imports/preview",
                Some(import_input(&source, &many_rows, json!([])))
            )
            .await
            .0,
        StatusCode::OK
    );
    let oversized = "x".repeat(256 * 1024 + 1);
    assert_eq!(
        alice
            .call(
                "POST",
                "/api/imports/preview",
                Some(import_input(&source, &oversized, json!([])))
            )
            .await
            .0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
}

#[tokio::test]
async fn mixed_id_imports_review_missing_ids_regardless_of_row_order() {
    let h = Harness::new().await;
    let mut alice = h.client("alice").await;
    for ids in [
        vec!["", "bank-1"],
        vec!["bank-1", ""],
        vec!["", "bank-1", "bank-2"],
        vec!["bank-2", "", "bank-1"],
    ] {
        let source = alice.source("Mixed-ID synthetic stream").await;
        let csv = format!(
            "date,description,amount,external_id\n{}",
            ids.iter()
                .map(|id| format!("2026-11-01,Mixed-ID coffee,-3.50,{id}\n"))
                .collect::<String>()
        );
        let (status, preview) = alice
            .call(
                "POST",
                "/api/imports/preview",
                Some(import_input(&source, &csv, json!([]))),
            )
            .await;
        assert_eq!(status, StatusCode::OK, "{preview}");
        for (row, id) in preview["rows"].as_array().unwrap().iter().zip(&ids) {
            assert_eq!(
                row["status"],
                if id.is_empty() { "review" } else { "new" },
                "unexpected classification for {ids:?}: {preview}"
            );
        }
        assert_eq!(
            alice
                .call(
                    "POST",
                    "/api/imports/commit",
                    Some(import_input(&source, &csv, json!([]))),
                )
                .await
                .0,
            StatusCode::UNPROCESSABLE_ENTITY
        );
        for table in ["transactions", "import_records"] {
            assert_eq!(
                sqlx::query_scalar::<_, i64>(&format!(
                    "SELECT count(*) FROM {table} WHERE source_id=?"
                ))
                .bind(&source)
                .fetch_one(&h.pool)
                .await
                .unwrap(),
                0,
                "failed import must leave no {table}"
            );
        }
        // Distinct stable IDs remain eligible even alongside an ambiguous ID-less row.
        let stable_records: Vec<usize> = ids
            .iter()
            .enumerate()
            .filter(|(_, id)| !id.is_empty())
            .map(|(index, _)| index + 2)
            .collect();
        let (status, result) = alice
            .call(
                "POST",
                "/api/imports/commit",
                Some(json!({"source_id":source,"csv":csv,"selected_records":stable_records})),
            )
            .await;
        assert_eq!(status, StatusCode::OK, "{result}");
        assert_eq!(result["added"], ids.len() - 1);
        assert_eq!(result["excluded"], 1);

        let blank_record = ids.iter().position(|id| id.is_empty()).unwrap() + 2;
        let kept = import_ok(
            &mut alice,
            &source,
            &csv,
            json!([{"record":blank_record,"action":"keep"}]),
        )
        .await;
        assert_eq!(kept["added"], 1);
        assert_eq!(kept["known"], ids.len() - 1);
        let repeated = import_ok(&mut alice, &source, &csv, json!([])).await;
        assert_eq!(repeated["added"], 0);
        assert_eq!(repeated["known"], ids.len());
    }
}

#[tokio::test]
async fn idless_imports_review_identical_rows_and_allow_deleted_rows_again() {
    let h = Harness::new().await;
    let mut alice = h.client("alice").await;
    let source = alice.source("ID-less synthetic stream").await;
    let one = "date,description,amount,external_id\n2026-11-01,ID-less coffee,-3.50,\n";
    let three =
        format!("{one}2026-11-01,ID-less coffee,-3.50,\n2026-11-02,ID-less coffee,-3.50,\n");
    let preview = alice
        .call(
            "POST",
            "/api/imports/preview",
            Some(import_input(&source, &three, json!([]))),
        )
        .await
        .1;
    assert_eq!(preview["rows"][0]["status"], "new");
    assert_eq!(preview["rows"][1]["status"], "review");
    assert_eq!(
        preview["rows"][1]["duplicate_reasons"],
        json!([{"kind":"same_file_fields","other_record":2}])
    );
    assert_eq!(preview["rows"][2]["status"], "new");
    assert_eq!(preview["rows"][2]["duplicate_reasons"], json!([]));
    assert_eq!(
        alice
            .call(
                "POST",
                "/api/imports/commit",
                Some(import_input(&source, &three, json!([])))
            )
            .await
            .0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM transactions")
            .fetch_one(&h.pool)
            .await
            .unwrap(),
        0
    );
    assert_eq!(
        import_ok(
            &mut alice,
            &source,
            &three,
            json!([{"record":3,"action":"keep"}])
        )
        .await["added"],
        3
    );
    let rows = alice
        .call("GET", "/api/transactions?month=2026-11", None)
        .await
        .1;
    for row in rows.as_array().unwrap() {
        assert_eq!(
            alice
                .call(
                    "DELETE",
                    &format!("/api/transactions/{}", row["id"].as_str().unwrap()),
                    None
                )
                .await
                .0,
            StatusCode::NO_CONTENT
        );
    }
    let preview = alice
        .call(
            "POST",
            "/api/imports/preview",
            Some(import_input(&source, one, json!([]))),
        )
        .await
        .1;
    assert_eq!(preview["rows"][0]["status"], "new");
    assert_eq!(
        import_ok(&mut alice, &source, one, json!([])).await["added"],
        1
    );
}

#[tokio::test]
async fn selected_imports_leave_exclusions_available_and_recheck_selected_rows() {
    let h = Harness::new().await;
    let mut alice = h.client("alice").await;
    let source = alice.source("Selected synthetic stream").await;
    let csv = "date,description,amount,external_id\n2026-11-01,One,-1.25,one\n2026-11-02,Two,-2.50,two\n2026-02-30,Invalid,1.234,bad\n";
    let input = |records: Value| json!({"source_id":source,"csv":csv,"selected_records":records,"decisions":[]});
    let (status, first) = alice
        .call("POST", "/api/imports/commit", Some(input(json!([2]))))
        .await;
    assert_eq!(status, StatusCode::OK, "{first}");
    assert_eq!(first["added"], 1);
    assert_eq!(first["excluded"], 2);
    assert_eq!(first["spending_cents"], "125");
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM import_records")
            .fetch_one(&h.pool)
            .await
            .unwrap(),
        1
    );
    let second = alice
        .call("POST", "/api/imports/commit", Some(input(json!([3]))))
        .await;
    assert_eq!(second.0, StatusCode::OK, "{}", second.1);
    assert_eq!(second.1["added"], 1);
    assert_eq!(second.1["spending_cents"], "250");
    assert_eq!(second.1["known"], 1);
    assert_eq!(
        alice
            .call("POST", "/api/imports/commit", Some(input(json!([2, 3]))))
            .await
            .1["added"],
        0
    );
    for invalid in [json!([4]), json!([2, 2]), json!([999])] {
        assert_eq!(
            alice
                .call("POST", "/api/imports/commit", Some(input(invalid)))
                .await
                .0,
            StatusCode::UNPROCESSABLE_ENTITY
        );
    }
    let mut bad = input(json!([]));
    bad["decisions"] = json!([{"record":2,"action":"keep"}]);
    assert_eq!(
        alice.call("POST", "/api/imports/commit", Some(bad)).await.0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    let manual = alice.entry(None, "2026-11-03", "3", "expense").await;
    let ambiguous = "date,description,amount,external_id\n2026-11-03,Synthetic entry,-3,manual-match\n2026-11-04,Another,-4,new\n";
    let partial = json!({"source_id":source,"csv":ambiguous,"selected_records":[3],"decisions":[]});
    assert_eq!(
        alice
            .call("POST", "/api/imports/commit", Some(partial))
            .await
            .1["added"],
        1
    );
    let matched = json!({"source_id":source,"csv":ambiguous,"selected_records":[2],"decisions":[{"record":2,"action":"match","transaction_id":manual}]});
    assert_eq!(
        alice
            .call("POST", "/api/imports/commit", Some(matched))
            .await
            .1["matched"],
        1
    );
    let entries = alice
        .call("GET", "/api/transactions?month=2026-11", None)
        .await
        .1;
    let entry = entries
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["id"] == manual)
        .unwrap();
    assert_eq!(entry["origin"], "manual");
    assert_eq!(entry["csv_linked"], true);
    assert!(
        entries
            .as_array()
            .unwrap()
            .iter()
            .filter(|r| r["id"] != manual)
            .all(|r| r["origin"] == "csv")
    );
}

#[tokio::test]
async fn deleting_all_imported_entries_allows_full_reimport() {
    let h = Harness::new().await;
    let mut alice = h.client("alice").await;
    let source = alice.source("Synthetic reimport").await;
    import_ok(&mut alice, &source, SMALL_IMPORT_CSV, json!([])).await;
    let ids: Vec<String> = sqlx::query_scalar("SELECT id FROM transactions")
        .fetch_all(&h.pool)
        .await
        .unwrap();
    assert_eq!(
        alice
            .call(
                "POST",
                "/api/transactions/bulk-delete",
                Some(json!({"ids":ids}))
            )
            .await
            .0,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        import_ok(&mut alice, &source, SMALL_IMPORT_CSV, json!([])).await["added"],
        16
    );
}

#[tokio::test]
async fn optional_import_sources_keep_repeats_and_review_cross_file_ids() {
    let h = Harness::new().await;
    let mut alice = h.client("alice").await;
    let mut bob = h.client("bob").await;
    let csv = "date,description,amount,external_id\n2026-11-01,Unspecified coffee,-3.50,bank-1\n2026-11-02,Unspecified salary,1000.00,bank-2\n";
    let input = json!({"csv":csv});
    let (status, preview) = alice
        .call("POST", "/api/imports/preview", Some(input.clone()))
        .await;
    assert_eq!(status, StatusCode::OK, "{preview}");
    assert_eq!(preview["rows"][0]["status"], "new");
    let result = alice
        .call("POST", "/api/imports/commit", Some(input.clone()))
        .await;
    assert_eq!(result.0, StatusCode::OK, "{}", result.1);
    assert_eq!(result.1["added"], 2);
    assert_eq!(alice.call("GET", "/api/sources", None).await.1, json!([]));
    let entries = alice.call("GET", "/api/entries", None).await.1;
    assert!(
        entries["entries"]
            .as_array()
            .unwrap()
            .iter()
            .all(|r| r["source_id"].is_null())
    );
    assert_eq!(
        alice
            .call("POST", "/api/imports/commit", Some(input.clone()))
            .await
            .1["known"],
        2
    );
    let overlap = json!({"csv":"date,description,amount,external_id\n2026-11-01,Unspecified coffee,-3.50,bank-1\n2026-11-03,Other bank purchase,-7.00,bank-2\n"});
    let preview = alice
        .call("POST", "/api/imports/preview", Some(overlap.clone()))
        .await
        .1;
    assert_eq!(preview["rows"][0]["status"], "review");
    assert_eq!(preview["rows"][1]["status"], "new");
    let mut matched = overlap;
    matched["decisions"] = json!([{"record":2,"action":"match","transaction_id":preview["rows"][0]["candidates"][0]["id"]}]);
    let committed = alice
        .call("POST", "/api/imports/commit", Some(matched))
        .await;
    assert_eq!(committed.0, StatusCode::OK, "{}", committed.1);
    assert_eq!(committed.1["matched"], 1);
    assert_eq!(committed.1["added"], 1);
    let history = alice.call("GET", "/api/imports/history", None).await.1;
    assert!(
        history["batches"]
            .as_array()
            .unwrap()
            .iter()
            .all(|b| b["source_name"] == "Not specified")
    );
    assert_eq!(
        bob.call("POST", "/api/imports/preview", Some(input))
            .await
            .1["rows"][0]["status"],
        "new"
    );
}

#[tokio::test]
async fn separate_bank_ids_cannot_share_a_manual_purchase() {
    let h = Harness::new().await;
    let mut alice = h.client("alice").await;
    let source = alice.source("Bank").await;
    let manual = alice.entry(None, "2026-01-02", "5", "expense").await;
    let mut input = json!({"source_id":source,"csv":"date,description,amount,external_id\n2026-01-02,Synthetic entry,-5,A\n2026-01-02,Synthetic entry,-5,B","decisions":[{"record":2,"action":"match","transaction_id":manual},{"record":3,"action":"match","transaction_id":manual}]});
    let path = "/api/imports/commit";
    assert_eq!(
        alice.call("POST", path, Some(input.clone())).await.0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    assert_eq!(
        alice.call("GET", "/api/imports/history", None).await.1["batches"],
        json!([])
    );
    input["decisions"][1] = json!({"record":3,"action":"keep"});
    let result = alice.call("POST", path, Some(input.clone())).await.1;
    assert_eq!(result["matched"], 1);
    assert_eq!(result["added"], 1);
    input["decisions"] = json!([]);
    assert_eq!(alice.call("POST", path, Some(input)).await.1["known"], 2);
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT sum(amount_cents) FROM transactions")
            .fetch_one(&h.pool)
            .await
            .unwrap(),
        -1000
    );
}

#[tokio::test]
async fn strict_csv_quotes_before_preview_and_commit() {
    let h = Harness::new().await;
    let mut client = h.client("alice").await;
    let profile = client
        .call(
            "POST",
            "/api/imports/profiles",
            Some(json!({"name":"Strict","layout":profile_layout()})),
        )
        .await
        .1;
    for end in ["\"A\n2026-01-04,Two,-7,B", "\"A\"x", "A\"", "\""] {
        for (prefix, input) in [
            (
                "",
                json!({"csv":format!("date,description,amount,external_id\n2026-01-03,One,-5,{end}")}),
            ),
            (
                "",
                json!({"profile_id":profile["id"],"profile_revision":profile["revision"],"csv":format!("Booking date;Name;Value;ID\n03.01.2026;One;-5;{end}")}),
            ),
            (
                "restore/",
                json!({"csv":format!("date,amount,description,category,labels,source,entry_ref,source_ref,origin,currency\n2026-01-03,-5,One,,[],,11111111-1111-1111-1111-111111111111,,manual,{end}")}),
            ),
        ] {
            for action in ["preview", "commit"] {
                let (status, error) = client
                    .call(
                        "POST",
                        &format!("/api/imports/{prefix}{action}"),
                        Some(input.clone()),
                    )
                    .await;
                assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{error}");
                assert!(error.to_string().contains("quoting"), "{error}");
            }
        }
    }
    let input = json!({"profile_id":profile["id"],"profile_revision":profile["revision"],"csv":"Booking date;Name;Value;ID\r\n03.01.2026;\"One; \"\"shop\"\"\r\nsecond line\";-5;A\r\n"});
    assert_eq!(
        client
            .call("POST", "/api/imports/commit", Some(input))
            .await
            .1["added"],
        1
    );
}
