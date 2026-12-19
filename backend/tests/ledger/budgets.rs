use super::*;

#[tokio::test]
async fn monthly_budgets_reserve_savings_match_income_and_keep_unset_distinct() {
    let h = Harness::new().await;
    let mut alice = h.client("alice").await;
    let mut bob = h.client("bob").await;
    let groceries = classification_item(&mut alice, "category", "Budget groceries").await;
    let leisure = classification_item(&mut alice, "category", "Budget leisure").await;
    let salary = alice.entry(None, "2026-11-01", "1000", "income").await;
    let food = alice.entry(None, "2026-11-02", "100", "expense").await;
    let old = alice.entry(None, "2026-10-01", "50", "expense").await;
    classify(
        &mut alice,
        json!({"ids":[food,old],"action":"set_category","category_id":groceries}),
    )
    .await;
    let fun = alice.entry(None, "2026-11-03", "10", "expense").await;
    classify(
        &mut alice,
        json!({"ids":[fun],"action":"set_category","category_id":leisure}),
    )
    .await;
    alice.entry(None, "2026-11-04", "50", "expense").await;
    alice.entry(None, "2026-11-30", "200", "expense").await;
    let foreign = bob.entry(None, "2026-11-01", "999", "income").await;
    let read = "/api/budgets/2026-11?as_of=2026-11-24";
    let empty = alice.call("GET", read, None).await.1;
    assert_eq!(empty["revision"], 0);
    assert!(
        empty["categories"]
            .as_array()
            .unwrap()
            .iter()
            .all(|c| c["budget_cents"].is_null())
    );
    let stale = json!({&salary:0});
    let mut draft = json!({"revision":0,"savings":"300","categories":[{"category_id":groceries,"amount":"300"},{"category_id":leisure,"amount":"0"}],"income":[{"id":null,"name":"Salary","amount":"2400","complete":false,"transaction_ids":[salary]},{"id":null,"name":"Freelance","amount":"200","complete":false,"transaction_ids":[]}]});
    assert_eq!(
        alice
            .send(
                "PUT",
                "/api/budgets/2026-11",
                Some(draft.clone()),
                false,
                ORIGIN
            )
            .await
            .0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        alice
            .call("PUT", "/api/budgets/2026-11", Some(draft.clone()))
            .await
            .0,
        StatusCode::OK
    );
    assert_eq!(
        alice
            .request(
                "DELETE",
                &format!("/api/transactions/{salary}"),
                None,
                true,
                ORIGIN,
                Some(stale)
            )
            .await
            .0,
        StatusCode::CONFLICT
    );
    let plan = alice.call("GET", read, None).await.1;
    for (category, expected) in [(&groceries, "30000"), (&leisure, "0")] {
        let path = format!("/api/insights/trends?year=2026&category_id={category}");
        let (status, report) = alice.call("GET", &path, None).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(report["months"][10]["category_target_cents"], expected);
        assert_eq!(report["months"][11]["category_target_cents"], Value::Null);
        assert_eq!(bob.call("GET", &path, None).await.0, StatusCode::NOT_FOUND);
    }
    assert_eq!(plan["from_recorded_cents"], "54000");
    assert_eq!(plan["including_pending_cents"], "214000");
    assert_eq!(plan["unallocated_cents"], "200000");
    assert_eq!(plan["unbudgeted_spending_cents"], "5000");
    assert_eq!(plan["targeted_spending_cents"], "11000");
    assert_eq!(plan["budget_remaining_cents"], "19000");
    assert_eq!(plan["income_difference_cents"], "-160000");
    assert_eq!(plan["income"][0]["received_cents"], "100000");
    assert_eq!(plan["income"][0]["pending_cents"], "140000");
    let category = plan["categories"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["category"]["id"] == groceries)
        .unwrap();
    assert_eq!(category["remaining_cents"], "20000");
    assert_eq!(category["year_spending_cents"], "15000");
    assert_eq!(category["year_budgeted_spending_cents"], "10000");
    assert_eq!(category["budgeted_months"], 1);
    let zero = plan["categories"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["category"]["id"] == leisure)
        .unwrap();
    assert_eq!(zero["budget_cents"], "0");
    assert_eq!(zero["remaining_cents"], "-1000");
    assert_eq!(bob.call("GET", read, None).await.1["income"], json!([]));
    assert_eq!(
        alice
            .call("PUT", "/api/budgets/2026-11", Some(draft.clone()))
            .await
            .0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    draft["revision"] = plan["revision"].clone();
    for i in 0..2 {
        draft["income"][i]["id"] = plan["income"][i]["id"].clone();
    }
    let mut bad = draft.clone();
    bad["income"][1]["transaction_ids"] = json!([salary]);
    assert_eq!(
        alice.call("PUT", "/api/budgets/2026-11", Some(bad)).await.0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    let mut bad = draft.clone();
    bad["income"][0]["transaction_ids"] = json!([foreign]);
    assert_eq!(
        alice.call("PUT", "/api/budgets/2026-11", Some(bad)).await.0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    let mut bad = draft.clone();
    bad["categories"][0]["amount"] = json!("-1");
    assert_eq!(
        alice.call("PUT", "/api/budgets/2026-11", Some(bad)).await.0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    assert_eq!(
        alice.call("GET", read, None).await.1["revision"],
        plan["revision"]
    );
    draft["income"][0]["complete"] = json!(true);
    assert_eq!(
        alice
            .call("PUT", "/api/budgets/2026-11", Some(draft))
            .await
            .0,
        StatusCode::OK
    );
    assert_eq!(
        alice.call("GET", read, None).await.1["pending_income_cents"],
        "20000"
    );
    let through = alice
        .call("GET", "/api/budgets/2026-11?as_of=2026-11-30", None)
        .await
        .1;
    assert_eq!(through["spending_cents"], "36000");
    let preview = alice
        .call(
            "GET",
            &format!("/api/classification/{groceries}/deletion-preview"),
            None,
        )
        .await
        .1;
    assert_eq!(preview["budget_month_count"], 1);
    assert_eq!(
        alice
            .call(
                "DELETE",
                &format!("/api/classification/{groceries}"),
                Some(json!({"token":preview["token"]}))
            )
            .await
            .0,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        alice.call("GET", read, None).await.1["budget_total_cents"],
        "0"
    );
}

#[tokio::test]
async fn budgets_protect_receipt_lifecycle_foreign_targets_and_reviewed_deletion() {
    let h = Harness::new().await;
    let mut alice = h.client("alice").await;
    let mut bob = h.client("bob").await;
    let cat = classification_item(&mut alice, "category", "Budget archive").await;
    let foreign = classification_item(&mut bob, "category", "Private budget").await;
    let receipt = alice.entry(None, "2026-11-01", "100", "income").await;
    let mut draft = json!({"revision":0,"savings":"0","categories":[{"category_id":cat,"amount":"0"}],"income":[{"id":null,"name":"Expected","amount":"100","complete":false,"transaction_ids":[receipt]}]});
    let mut invalid = draft.clone();
    invalid["categories"][0]["category_id"] = json!(foreign);
    assert_eq!(
        alice
            .call("PUT", "/api/budgets/2026-11", Some(invalid))
            .await
            .0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        alice
            .call("PUT", "/api/budgets/2026-11", Some(draft.clone()))
            .await
            .0,
        StatusCode::OK
    );
    let saved = alice
        .call("GET", "/api/budgets/2026-11?as_of=2026-11-24", None)
        .await
        .1;
    let mut copied = draft.clone();
    copied["income"][0]["id"] = saved["income"][0]["id"].clone();
    copied["income"][0]["transaction_ids"] = json!([]);
    assert_eq!(
        alice
            .call("PUT", "/api/budgets/2026-12", Some(copied))
            .await
            .0,
        StatusCode::NOT_FOUND
    );
    let preview = alice
        .call(
            "GET",
            &format!("/api/classification/{cat}/deletion-preview"),
            None,
        )
        .await
        .1;
    draft["revision"] = saved["revision"].clone();
    draft["income"][0]["id"] = saved["income"][0]["id"].clone();
    draft["savings"] = json!("10");
    assert_eq!(
        alice
            .call("PUT", "/api/budgets/2026-11", Some(draft.clone()))
            .await
            .0,
        StatusCode::OK
    );
    assert_eq!(
        alice
            .call(
                "DELETE",
                &format!("/api/classification/{cat}"),
                Some(json!({"token":preview["token"]}))
            )
            .await
            .0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    alice
        .call(
            "PUT",
            &format!("/api/classification/{cat}"),
            Some(json!({"name":"Budget archive","color":"blue","archived":true})),
        )
        .await;
    draft["revision"] = json!(2);
    assert_eq!(
        alice
            .call("PUT", "/api/budgets/2026-11", Some(draft.clone()))
            .await
            .0,
        StatusCode::OK
    );
    let mut new_month = draft.clone();
    new_month["revision"] = json!(0);
    new_month["income"] = json!([]);
    assert_eq!(
        alice
            .call("PUT", "/api/budgets/2026-12", Some(new_month))
            .await
            .0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    // Simulate a normal ledger edit moving a previously matched receipt to another month.
    sqlx::query("UPDATE transactions SET date='2026-10-01' WHERE id=?")
        .bind(&receipt)
        .execute(&h.pool)
        .await
        .unwrap();
    let changed = alice
        .call("GET", "/api/budgets/2026-11?as_of=2026-11-24", None)
        .await
        .1;
    assert_eq!(changed["income"][0]["received_cents"], "0");
    assert_eq!(changed["income"][0]["pending_cents"], "10000");
    assert_eq!(changed["income"][0]["invalid_receipt_count"], 1);
    let october = json!({"revision":0,"savings":"0","categories":[],"income":[{"id":null,"name":"Moved receipt","amount":"100","complete":false,"transaction_ids":[receipt]}]});
    assert_eq!(
        alice
            .call("PUT", "/api/budgets/2026-10", Some(october))
            .await
            .0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    let mut anonymous = Client {
        app: h.app.clone(),
        cookie: None,
        csrf: None,
    };
    assert_eq!(
        anonymous
            .call("GET", "/api/budgets/2026-11?as_of=2026-11-24", None)
            .await
            .0,
        StatusCode::UNAUTHORIZED
    );
}

#[tokio::test]
async fn budget_receipt_changes_protect_imported_income_without_noop_revision_changes() {
    let h = Harness::new().await;
    let mut alice = h.client("alice").await;
    let csv =
        "date,description,amount,external_id\n2026-11-01,Imported budget salary,1000.00,salary-1\n";
    assert_eq!(
        alice
            .call("POST", "/api/imports/commit", Some(json!({"csv":csv})))
            .await
            .0,
        StatusCode::OK
    );
    let id = alice.call("GET", "/api/entries", None).await.1["entries"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let revision = |id: String, pool: SqlitePool| async move {
        sqlx::query_scalar::<_, i64>("SELECT revision FROM transactions WHERE id=?")
            .bind(id)
            .fetch_one(&pool)
            .await
            .unwrap()
    };
    let before = revision(id.clone(), h.pool.clone()).await;
    let mut plan = json!({"revision":0,"savings":"0","categories":[],"income":[{"id":null,"name":"Salary","amount":"1000","complete":false,"transaction_ids":[id]}]});
    assert_eq!(
        alice
            .call("PUT", "/api/budgets/2026-11", Some(plan.clone()))
            .await
            .0,
        StatusCode::OK
    );
    let after = revision(id.clone(), h.pool.clone()).await;
    assert_eq!(after, before + 1);
    let saved = alice
        .call("GET", "/api/budgets/2026-11?as_of=2026-11-24", None)
        .await
        .1;
    plan["revision"] = saved["revision"].clone();
    plan["income"][0]["id"] = saved["income"][0]["id"].clone();
    assert_eq!(
        alice
            .call("PUT", "/api/budgets/2026-11", Some(plan))
            .await
            .0,
        StatusCode::OK
    );
    assert_eq!(revision(id, h.pool.clone()).await, after);
    let batch = alice.call("GET", "/api/imports/history", None).await.1["batches"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let review = alice
        .call("GET", &format!("/api/imports/history/{batch}"), None)
        .await
        .1;
    assert_eq!(review["edited"], 1);
}

#[tokio::test]
async fn large_supported_budget_and_capped_duplicate_candidates() {
    let h = Harness::new().await;
    let mut alice = h.client("alice").await;
    let income=(0..100).map(|i|json!({"name":format!("{i}{}","é".repeat(90)),"amount":"1","complete":false,"transaction_ids":[]})).collect::<Vec<_>>();
    let plan = json!({"revision":0,"savings":"0","income":income,"categories":[]});
    assert!(plan.to_string().len() > 16 * 1024);
    let response = alice.call("PUT", "/api/budgets/2026-03", Some(plan)).await;
    assert_eq!(response.0, StatusCode::OK, "{response:?}");
    let saved = alice
        .call("GET", "/api/budgets/2026-03?as_of=2026-03-31", None)
        .await
        .1;
    assert_eq!(saved["income"].as_array().unwrap().len(), 100);
    let source = alice.source("Card").await;
    let input = import_input(
        &source,
        "date,description,amount,external_id\n2026-03-01,Synthetic entry,-1.00,\n",
        json!([]),
    );
    for n in 1..=21 {
        alice.entry(None, "2026-03-01", "1", "expense").await;
        if n >= 20 {
            let result = alice
                .call("POST", "/api/imports/preview", Some(input.clone()))
                .await
                .1;
            let row = &result["rows"][0];
            assert_eq!(row["status"], "review");
            assert_eq!(row["candidates"].as_array().unwrap().len(), 20);
            assert_eq!(row["more_candidates"], n > 20);
        }
    }
}
