use super::*;

#[tokio::test]
async fn manual_tracking_works_without_sources_balances_or_opening_dates() {
    let h = Harness::new().await;
    let mut alice = h.client("alice").await;
    assert_eq!(alice.call("GET", "/api/sources", None).await.1, json!([]));
    // Omitted and explicit-null source are both supported.
    let mut income = entry(None, "2026-11-02", "2000", "income");
    income.as_object_mut().unwrap().remove("source_id");
    assert_eq!(
        alice
            .call("POST", "/api/transactions", Some(income))
            .await
            .0,
        StatusCode::CREATED
    );
    let expense = alice.entry(None, "2026-11-03", "12,34", "expense").await;
    alice.entry(None, "2026-12-01", "999", "income").await;
    alice.entry(None, "2020-01-01", "10", "expense").await;
    let summary = alice
        .call("GET", "/api/summary?month=2026-11", None)
        .await
        .1;
    assert_eq!(summary["income_cents"], "200000");
    assert_eq!(summary["spending_cents"], "1234");
    assert_eq!(summary["net_cents"], "198766");
    assert_eq!(summary["transaction_count"], 2);
    let rows = alice
        .call("GET", "/api/transactions?month=2026-11", None)
        .await
        .1;
    assert!(rows[0]["source_id"].is_null());
    assert!(rows[0]["source_name"].is_null());
    assert_eq!(
        alice
            .call(
                "PUT",
                &format!("/api/transactions/{expense}"),
                Some(entry(None, "2026-11-03", "13.34", "expense"))
            )
            .await
            .0,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        alice
            .call("GET", "/api/summary?month=2026-11", None)
            .await
            .1["spending_cents"],
        "1334"
    );
    assert_eq!(
        alice
            .call("DELETE", &format!("/api/transactions/{expense}"), None)
            .await
            .0,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        alice
            .call("GET", "/api/summary?month=2026-11", None)
            .await
            .1["spending_cents"],
        "0"
    );
}

#[tokio::test]
async fn source_metadata_filters_entries_and_can_be_attached_or_removed() {
    let h = Harness::new().await;
    let mut alice = h.client("alice").await;
    let source = alice.source("N26").await;
    let manual = alice.entry(None, "2026-11-01", "20", "expense").await;
    alice
        .entry(Some(&source), "2026-11-01", "10", "expense")
        .await;
    let path = format!("/api/summary?month=2026-11&source_id={source}");
    assert_eq!(
        alice.call("GET", &path, None).await.1["spending_cents"],
        "1000"
    );
    assert_eq!(
        alice
            .call("GET", "/api/summary?month=2026-11", None)
            .await
            .1["spending_cents"],
        "3000"
    );
    assert_eq!(
        alice
            .call(
                "PUT",
                &format!("/api/transactions/{manual}"),
                Some(entry(Some(&source), "2026-11-01", "20", "expense"))
            )
            .await
            .0,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        alice.call("GET", &path, None).await.1["spending_cents"],
        "3000"
    );
    assert_eq!(
        alice
            .call(
                "PUT",
                &format!("/api/transactions/{manual}"),
                Some(entry(None, "2026-11-01", "20", "expense"))
            )
            .await
            .0,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        alice.call("GET", &path, None).await.1["spending_cents"],
        "1000"
    );
    let rows = alice
        .call(
            "GET",
            &format!("/api/transactions?month=2026-11&source_id={source}"),
            None,
        )
        .await
        .1;
    assert_eq!(rows[0]["source_name"], "N26");
    assert_eq!(rows.as_array().unwrap().len(), 1);
    let sources = alice.call("GET", "/api/sources", None).await.1;
    assert!(sources[0].get("balance_cents").is_none());
}

#[tokio::test]
async fn sources_and_sourceless_entries_are_isolated_between_users() {
    let h = Harness::new().await;
    let mut alice = h.client("alice").await;
    let mut bob = h.client("bob").await;
    let source = alice.source("N26").await;
    let transaction = alice.entry(None, "2026-11-02", "10", "expense").await;
    let bob_source = bob.source("Erste").await;
    assert_eq!(
        bob.call("GET", "/api/transactions?month=2026-11", None)
            .await
            .1,
        json!([])
    );
    assert_eq!(
        bob.call("GET", "/api/summary?month=2026-11", None).await.1["transaction_count"],
        0
    );
    for path in [
        format!("/api/summary?month=2026-11&source_id={source}"),
        format!("/api/transactions?month=2026-11&source_id={source}"),
    ] {
        assert_eq!(bob.call("GET", &path, None).await.0, StatusCode::NOT_FOUND);
    }
    assert_eq!(
        bob.call(
            "POST",
            "/api/transactions",
            Some(entry(Some(&source), "2026-11-02", "99", "expense"))
        )
        .await
        .0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        bob.call(
            "PUT",
            &format!("/api/transactions/{transaction}"),
            Some(entry(Some(&bob_source), "2026-11-02", "99", "income"))
        )
        .await
        .0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        bob.call("DELETE", &format!("/api/transactions/{transaction}"), None)
            .await
            .0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        alice
            .call("GET", "/api/summary?month=2026-11", None)
            .await
            .1["spending_cents"],
        "1000"
    );
}

#[tokio::test]
async fn invalid_inputs_and_retired_balance_routes_do_not_mutate_data() {
    let h = Harness::new().await;
    let mut alice = h.client("alice").await;
    for body in [
        entry(None, "2026-11-02", "0", "expense"),
        entry(None, "2026-11-02", "-1", "expense"),
        entry(None, "2026-11-02", "12.345", "income"),
        entry(None, "2026-11-31", "1", "expense"),
        entry(None, "2026-11-01", "92233720368547758.08", "income"),
    ] {
        assert_eq!(
            alice.call("POST", "/api/transactions", Some(body)).await.0,
            StatusCode::UNPROCESSABLE_ENTITY
        );
    }
    for (method, path, body) in [
        ("GET", "/api/accounts", None),
        ("POST", "/api/accounts", Some(json!({"name":"Retired"}))),
        ("GET", "/api/accounts/anything/snapshots", None),
        (
            "POST",
            "/api/accounts/anything/snapshots",
            Some(json!({"as_of_date":"2026-11-01","balance":"100"})),
        ),
        ("DELETE", "/api/accounts/anything/snapshots/anything", None),
    ] {
        assert_eq!(
            alice.call(method, path, body).await.0,
            StatusCode::NOT_FOUND
        );
    }
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM transactions")
            .fetch_one(&h.pool)
            .await
            .unwrap(),
        0
    );
}

#[tokio::test]
async fn inline_fields_provenance_and_bulk_deletion_enforce_ownership_and_atomicity() {
    let h = Harness::new().await;
    let mut alice = h.client("alice").await;
    let mut bob = h.client("bob").await;
    let source = alice.source("Owned stream").await;
    let foreign_source = bob.source("Foreign stream").await;
    let manual = alice.entry(None, "2026-11-01", "1.25", "expense").await;
    let foreign = bob.entry(None, "2026-11-01", "2.50", "expense").await;
    let path = format!("/api/transactions/{manual}");
    for input in [
        json!({"field":"description","value":"Edited"}),
        json!({"field":"amount","value":"2.34","kind":"income"}),
        json!({"field":"date","value":"2026-11-02"}),
        json!({"field":"source","value":source}),
    ] {
        assert_eq!(
            alice.call("PATCH", &path, Some(input)).await.0,
            StatusCode::NO_CONTENT
        );
    }
    let row = alice
        .call("GET", "/api/transactions?month=2026-11", None)
        .await
        .1[0]
        .clone();
    assert_eq!(row["description"], "Edited");
    assert_eq!(row["amount_cents"], "234");
    assert_eq!(row["date"], "2026-11-02");
    assert_eq!(row["source_id"], source);
    assert_eq!(row["origin"], "manual");
    assert_eq!(row["csv_linked"], false);
    assert_eq!(
        bob.call(
            "PATCH",
            &path,
            Some(json!({"field":"description","value":"Forbidden"}))
        )
        .await
        .0,
        StatusCode::NOT_FOUND
    );
    for bad in [
        json!({"field":"source","value":foreign_source}),
        json!({"field":"amount","value":"1.234","kind":"expense"}),
        json!({"field":"date","value":"2026-02-30"}),
        json!({"field":"origin","value":"csv"}),
    ] {
        assert!(!alice.call("PATCH", &path, Some(bad)).await.0.is_success());
    }
    assert_eq!(
        alice
            .send(
                "PATCH",
                &path,
                Some(json!({"field":"description","value":"No CSRF"})),
                false,
                ORIGIN
            )
            .await
            .0,
        StatusCode::FORBIDDEN
    );
    import_ok(&mut alice, &source, SMALL_IMPORT_CSV, json!([])).await;
    let rows = alice
        .call("GET", "/api/transactions?month=2026-11", None)
        .await
        .1;
    let imported = rows
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["origin"] == "csv")
        .unwrap()["id"]
        .as_str()
        .unwrap();
    let evidence_path = format!("/api/transactions/{imported}/provenance");
    let evidence = alice.call("GET", &evidence_path, None).await;
    assert_eq!(evidence.0, StatusCode::OK);
    assert_eq!(evidence.1[0]["source_name"], "Owned stream");
    assert_eq!(
        bob.call("GET", &evidence_path, None).await.0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        alice
            .call(
                "POST",
                "/api/transactions/bulk-delete",
                Some(json!({"ids":[manual,foreign]}))
            )
            .await
            .0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        alice
            .call("GET", "/api/transactions?month=2026-11", None)
            .await
            .1
            .as_array()
            .unwrap()
            .len(),
        9
    );
    for ids in [json!([]), json!([manual, manual]), json!(["missing"])] {
        assert!(
            !alice
                .call(
                    "POST",
                    "/api/transactions/bulk-delete",
                    Some(json!({"ids":ids}))
                )
                .await
                .0
                .is_success()
        );
    }
    assert_eq!(
        alice
            .send(
                "POST",
                "/api/transactions/bulk-delete",
                Some(json!({"ids":[manual]})),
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
                "/api/transactions/bulk-delete",
                Some(json!({"ids":[manual,imported]}))
            )
            .await
            .0,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        import_ok(&mut alice, &source, SMALL_IMPORT_CSV, json!([])).await["added"],
        1
    );
    assert_eq!(
        bob.call("GET", "/api/transactions?month=2026-11", None)
            .await
            .1
            .as_array()
            .unwrap()
            .len(),
        1
    );
}

#[tokio::test]
async fn transaction_editor_saves_a_delta_atomically_and_checks_ownership() {
    let h = Harness::new().await;
    let mut alice = h.client("alice").await;
    let mut bob = h.client("bob").await;
    let id = alice.entry(None, "2026-11-01", "10", "expense").await;
    let path = format!("/api/transactions/{id}");
    let source = alice.source("Receipt source").await;
    let category = classification_item(&mut alice, "category", "Dining").await;
    let label = classification_item(&mut alice, "label", "Trip").await;
    let other_label = classification_item(&mut alice, "label", "Work").await;
    let foreign_label = classification_item(&mut bob, "label", "Foreign").await;

    // These edits may have arrived after the editor loaded its draft.
    assert_eq!(
        alice
            .call(
                "PATCH",
                &path,
                Some(json!({"field":"source","value":source}))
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
                Some(json!({
                    "ids":[id],"action":"add_labels","label_ids":[other_label]
                }))
            )
            .await
            .0,
        StatusCode::NO_CONTENT
    );
    let edit = json!({
        "changes":[{"field":"amount","value":"12.34","kind":"expense"},{"field":"date","value":"2026-11-02"}],
        "category":{"id":category},
        "add_label_ids":[label]
    });
    assert_eq!(
        bob.call("PATCH", &path, Some(edit.clone())).await.0,
        StatusCode::NOT_FOUND
    );
    let mut rejected = edit.clone();
    rejected["add_label_ids"] = json!([label, foreign_label]);
    assert_eq!(
        alice.call("PATCH", &path, Some(rejected)).await.0,
        StatusCode::NOT_FOUND
    );
    let rows = "/api/transactions?month=2026-11";
    let before = alice.call("GET", rows, None).await.1;
    assert_eq!(before[0]["amount_cents"], "-1000");
    assert_eq!(before[0]["date"], "2026-11-01");
    assert_eq!(before[0]["category"], json!(null));
    assert_eq!(before[0]["labels"].as_array().unwrap().len(), 1);
    assert_eq!(before[0]["labels"][0]["id"], other_label);

    assert_eq!(
        alice.call("PATCH", &path, Some(edit)).await.0,
        StatusCode::NO_CONTENT
    );
    let after = alice.call("GET", rows, None).await.1;
    assert_eq!(after[0]["amount_cents"], "-1234");
    assert_eq!(after[0]["date"], "2026-11-02");
    assert_eq!(after[0]["source_id"], source);
    assert_eq!(after[0]["category"]["id"], category);
    assert_eq!(after[0]["labels"][0]["id"], label);
    assert_eq!(after[0]["labels"][1]["id"], other_label);
}

#[tokio::test]
async fn stale_revision_blocks_edits_and_whole_deletion() {
    let h = Harness::new().await;
    let mut alice = h.client("alice").await;
    let id = alice.entry(None, "2026-01-01", "20", "expense").await;
    let other = alice.entry(None, "2026-01-02", "10", "expense").await;
    let path = format!("/api/transactions/{id}");
    let rows = alice.call("GET", "/api/entries", None).await.1;
    let stale = json!({&id:rows["entries"][1]["revision"],&other:rows["entries"][0]["revision"]});
    let amount = |value: &str| Some(json!({"field":"amount","kind":"expense","value":value}));
    assert_eq!(
        alice
            .request(
                "PATCH",
                &path,
                amount("25"),
                true,
                ORIGIN,
                Some(stale.clone())
            )
            .await
            .0,
        StatusCode::NO_CONTENT
    );
    for (method, url, body) in [
        ("PATCH", path.as_str(), amount("22")),
        ("DELETE", &path, None),
        (
            "POST",
            "/api/transactions/bulk-delete",
            Some(json!({"ids":[other,id]})),
        ),
    ] {
        assert_eq!(
            alice
                .request(method, url, body, true, ORIGIN, Some(stale.clone()))
                .await
                .0,
            StatusCode::CONFLICT
        );
    }
    assert_eq!(
        alice
            .send("PATCH", &path, amount("22"), true, ORIGIN)
            .await
            .0,
        StatusCode::CONFLICT
    );
    let rows = alice.call("GET", "/api/entries", None).await.1;
    assert_eq!(rows["totals"]["spending_cents"], "3500");
}

#[tokio::test]
async fn retry_keys_are_atomic_and_scoped_to_the_owner() {
    let h = Harness::new().await;
    let keyed = |mut client: Client| {
        client.app = client.app.layer(axum::middleware::map_request(
            |mut req: Request<Body>| async move {
                req.headers_mut().insert(
                    "idempotency-key",
                    "aaaaaaaa-1111-1111-1111-111111111111".parse().unwrap(),
                );
                req
            },
        ));
        client
    };
    let mut alice = keyed(h.client("alice").await);
    let mut retry = alice.clone();
    let mut bob = keyed(h.client("bob").await);
    let path = "/api/transactions";
    let input = Some(entry(None, "2026-01-03", "5", "expense"));
    let ((a, first), (b, second)) = tokio::join!(
        alice.call("POST", path, input.clone()),
        retry.call("POST", path, input.clone())
    );
    assert!(matches!(
        (a, b),
        (StatusCode::CREATED, StatusCode::OK) | (StatusCode::OK, StatusCode::CREATED)
    ));
    assert_eq!(first, second);
    assert_eq!(
        alice
            .call(
                "POST",
                path,
                Some(entry(None, "2026-01-03", "6", "expense"))
            )
            .await
            .0,
        StatusCode::CONFLICT
    );
    let (status, other) = bob.call("POST", path, input).await;
    assert_eq!(status, StatusCode::CREATED);
    assert_ne!(other, first);
    assert_eq!(
        alice.call("GET", "/api/entries", None).await.1["totals"]["spending_cents"],
        "500"
    );
}
