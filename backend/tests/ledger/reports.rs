use super::*;

#[tokio::test]
async fn workspace_pagination_totals_dates_search_and_dashboard_are_owned() {
    let h = Harness::new().await;
    let mut alice = h.client("alice").await;
    let mut bob = h.client("bob").await;
    let source = alice.source("Report fixture").await;
    import_ok(&mut alice, &source, SMALL_IMPORT_CSV, json!([])).await;
    bob.entry(None, "2026-11-01", "9999", "expense").await;
    let (status, first) = alice.call("GET", "/api/entries?page_size=5", None).await;
    assert_eq!(status, StatusCode::OK, "{first}");
    assert_eq!(first["entries"].as_array().unwrap().len(), 5);
    assert_eq!(first["pages"], 4);
    assert_eq!(first["totals"]["transaction_count"], 16);
    assert_eq!(first["totals"]["spending_cents"], "202403");
    let second = alice
        .call("GET", "/api/entries?page_size=5&page=2", None)
        .await
        .1;
    assert!(second["entries"].as_array().unwrap().iter().all(|r| {
        !first["entries"]
            .as_array()
            .unwrap()
            .iter()
            .any(|a| a["id"] == r["id"])
    }));
    let all = alice
        .call("GET", "/api/entries?page_size=100", None)
        .await
        .1;
    let mut ranked = all["entries"].as_array().unwrap().clone();
    ranked.sort_by_key(|row| {
        std::cmp::Reverse(
            row["amount_cents"]
                .as_str()
                .unwrap()
                .parse::<i64>()
                .unwrap()
                .unsigned_abs(),
        )
    });
    let (status, highest) = alice
        .call("GET", "/api/entries?page_size=5&sort=highest&page=2", None)
        .await;
    assert_eq!(status, StatusCode::OK, "{highest}");
    assert_eq!(highest["entries"].as_array().unwrap(), &ranked[5..10]);
    assert_eq!(highest["totals"], first["totals"]);
    let november = alice
        .call("GET", "/api/entries?start=2026-11-01&end=2026-11-30", None)
        .await
        .1;
    assert_eq!(november["totals"]["spending_cents"], "106379");
    let day = alice
        .call("GET", "/api/entries?start=2026-11-01&end=2026-11-01", None)
        .await
        .1;
    assert_eq!(day["totals"]["transaction_count"], 1);
    assert!(
        day["entries"]
            .as_array()
            .unwrap()
            .iter()
            .all(|r| r["date"] == "2026-11-01")
    );
    let coffee = alice.call("GET", "/api/entries?q=COFFEE", None).await.1;
    assert!(coffee["totals"]["transaction_count"].as_u64().unwrap() > 0);
    assert!(coffee["entries"].as_array().unwrap().iter().all(|r| {
        r["description"]
            .as_str()
            .unwrap()
            .to_lowercase()
            .contains("coffee")
    }));
    let dashboard = alice
        .call("GET", "/api/dashboard?month=2026-11", None)
        .await
        .1;
    assert_eq!(dashboard["monthly"]["spending_cents"], "106379");
    assert_eq!(dashboard["yearly"]["spending_cents"], "202403");
    assert_eq!(dashboard["months"].as_array().unwrap().len(), 12);
    assert_eq!(dashboard["latest"].as_array().unwrap().len(), 5);
    assert_eq!(
        bob.call("GET", "/api/entries", None).await.1["totals"]["transaction_count"],
        1
    );
    for path in [
        "/api/entries?start=2026-02-30",
        "/api/entries?start=2026-12-01&end=2026-01-01",
        "/api/entries?page=0",
        "/api/entries?page_size=101",
        "/api/dashboard?month=2026-13",
    ] {
        assert_eq!(
            alice.call("GET", path, None).await.0,
            StatusCode::UNPROCESSABLE_ENTITY,
            "{path}"
        );
    }
    assert_eq!(
        alice
            .call("GET", "/api/dashboard?month=9999-12", None)
            .await
            .0,
        StatusCode::OK
    );
}

#[tokio::test]
async fn yearly_insights_and_average_splits_use_explicit_months_and_exact_cents() {
    let h = Harness::new().await;
    let mut alice = h.client("alice").await;
    let mut bob = h.client("bob").await;
    let a = classification_item(&mut alice, "category", "A pie").await;
    let b = classification_item(&mut alice, "category", "B pie").await;
    let jan = alice.entry(None, "2026-01-31", "10", "expense").await;
    let mar = alice.entry(None, "2026-03-31", "20", "expense").await;
    classify(
        &mut alice,
        json!({"ids":[jan],"action":"set_category","category_id":a}),
    )
    .await;
    classify(
        &mut alice,
        json!({"ids":[mar],"action":"set_category","category_id":b}),
    )
    .await;
    alice.entry(None, "2026-01-01", "0.01", "expense").await;
    alice.entry(None, "2026-02-01", "999", "expense").await;
    bob.entry(None, "2026-03-01", "8888", "expense").await;
    let path = "/api/insights/split?month=2026-03&as_of=2026-04-01&average_months=2026-01,2026-03";
    let (status, split) = alice.call("GET", path, None).await;
    assert_eq!(status, StatusCode::OK, "{split}");
    assert_eq!(split["current_total_cents"], "2000");
    assert_eq!(split["average_total_cents"], "1501");
    let sum: i64 = split["average"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["amount_cents"].as_str().unwrap().parse::<i64>().unwrap())
        .sum();
    assert_eq!(sum, 1501);
    assert_eq!(split["selected_months"], json!(["2026-01", "2026-03"]));
    let entries = alice
        .call(
            "GET",
            "/api/entries?months=2026-01,2026-03&entry_type=spending",
            None,
        )
        .await
        .1;
    assert_eq!(entries["totals"]["spending_cents"], "3001");
    assert_eq!(entries["totals"]["transaction_count"], 3);
    let (status, year) = alice
        .call(
            "GET",
            &format!("/api/insights/trends?year=2026&category_id={a}"),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{year}");
    assert_eq!(year["months"].as_array().unwrap().len(), 12);
    assert_eq!(year["months"][0]["month"], "2026-01");
    assert_eq!(year["months"][11]["month"], "2026-12");
    assert_eq!(year["months"][0]["category_spending_cents"], "1000");
    let empty = alice
        .call(
            "GET",
            "/api/insights/split?month=2026-03&as_of=2026-04-01&average_months=",
            None,
        )
        .await
        .1;
    assert_eq!(empty["average"], json!([]));
    assert_eq!(empty["average_total_cents"], "0");
    for bad in [
        "/api/insights/split?month=2026-03&as_of=2026-04-01&average_months=2026-04",
        "/api/insights/split?month=2026-03&as_of=2026-04-01&average_months=2025-12",
        "/api/entries?months=2026-01,2026-01",
        "/api/entries?months=2026-13",
        "/api/insights/trends?year=0000",
    ] {
        assert_eq!(
            alice.call("GET", bad, None).await.0,
            StatusCode::UNPROCESSABLE_ENTITY,
            "{bad}"
        );
    }
    let other = bob.call("GET", path, None).await.1;
    assert_eq!(other["current_total_cents"], "888800");
}

#[tokio::test]
async fn insight_trends_cover_rolling_months_categories_ownership_and_boundaries() {
    let h = Harness::new().await;
    let mut alice = h.client("alice").await;
    let mut bob = h.client("bob").await;
    let food = classification_item(&mut alice, "category", "Food trend").await;
    let tag = classification_item(&mut alice, "label", "Shared").await;
    let tag2 = classification_item(&mut alice, "label", "Other").await;
    let foreign = classification_item(&mut bob, "category", "Foreign trend").await;
    for (date, amount, kind) in [
        ("2025-10-31", "12.34", "expense"),
        ("2025-12-31", "10", "expense"),
        ("2026-01-01", "20", "expense"),
        ("2026-01-31", "100", "income"),
    ] {
        let entry = alice.entry(None, date, amount, kind).await;
        classify(
            &mut alice,
            json!({"ids":[entry],"action":"set_category","category_id":food}),
        )
        .await;
        classify(
            &mut alice,
            json!({"ids":[entry],"action":"add_labels","label_ids":[tag,tag2]}),
        )
        .await;
    }
    alice.entry(None, "2026-03-31", "5", "expense").await;
    alice.entry(None, "2025-09-30", "999", "expense").await;
    alice.entry(None, "2026-04-01", "888", "expense").await;
    bob.entry(None, "2026-01-01", "9999", "expense").await;
    alice
        .call(
            "PUT",
            &format!("/api/classification/{food}"),
            Some(json!({"name":"Food trend","color":"blue","archived":true})),
        )
        .await;
    let path = format!("/api/insights/trends?month=2026-03&months=6&category_id={food}");
    let (status, report) = alice.call("GET", &path, None).await;
    assert_eq!(status, StatusCode::OK, "{report}");
    assert_eq!(report["category"]["archived"], true);
    let months = report["months"].as_array().unwrap();
    assert_eq!(months.len(), 6);
    assert_eq!(months[0]["month"], "2025-10");
    assert_eq!(months[5]["month"], "2026-03");
    assert_eq!(
        months
            .iter()
            .map(|m| m["category_spending_cents"].as_str().unwrap())
            .collect::<Vec<_>>(),
        vec!["1234", "0", "1000", "2000", "0", "0"]
    );
    assert_eq!(months[1]["transaction_count"], 0);
    assert_eq!(months[3]["income_cents"], "10000");
    assert_eq!(months[3]["spending_cents"], "2000");
    assert_eq!(months[3]["net_cents"], "8000");
    assert_eq!(months[3]["category_entry_count"], 1);
    let expenses = alice.call("GET", &format!("/api/entries?start=2026-01-01&end=2026-01-31&category_ids={food}&entry_type=spending"), None).await.1;
    assert_eq!(
        expenses["totals"]["spending_cents"],
        months[3]["category_spending_cents"]
    );
    let uncategorized = alice
        .call("GET", "/api/insights/trends?month=2026-03", None)
        .await
        .1;
    assert_eq!(uncategorized["category"], Value::Null);
    assert_eq!(uncategorized["months"][5]["category_spending_cents"], "500");
    assert_eq!(uncategorized["months"][3]["category_spending_cents"], "0");
    for (filter, expected) in [
        (
            format!("month=2026-03&category_id={foreign}"),
            StatusCode::NOT_FOUND,
        ),
        (
            format!("month=2026-03&category_id={tag}"),
            StatusCode::NOT_FOUND,
        ),
        (
            "month=2026-03&category_id=bad".into(),
            StatusCode::UNPROCESSABLE_ENTITY,
        ),
        (
            "month=2026-03&months=5".into(),
            StatusCode::UNPROCESSABLE_ENTITY,
        ),
        ("month=0000-01".into(), StatusCode::UNPROCESSABLE_ENTITY),
        ("month=2026-13".into(), StatusCode::UNPROCESSABLE_ENTITY),
    ] {
        assert_eq!(
            alice
                .call("GET", &format!("/api/insights/trends?{filter}"), None)
                .await
                .0,
            expected
        );
    }
    let minimum = alice
        .call("GET", "/api/insights/trends?month=0001-02&months=12", None)
        .await
        .1;
    assert_eq!(minimum["months"].as_array().unwrap().len(), 2);
    assert_eq!(minimum["months"][0]["month"], "0001-01");
    alice.entry(None, "9999-12-31", "0.01", "expense").await;
    let maximum = alice
        .call("GET", "/api/insights/trends?month=9999-12&months=12", None)
        .await
        .1;
    assert_eq!(maximum["months"].as_array().unwrap().len(), 12);
    assert_eq!(maximum["months"][11]["spending_cents"], "1");
    let other = bob
        .call("GET", "/api/insights/trends?month=2026-03", None)
        .await
        .1;
    assert_eq!(other["months"][3]["spending_cents"], "999900");
    let mut anonymous = Client {
        app: h.app.clone(),
        cookie: None,
        csrf: None,
    };
    assert_eq!(
        anonymous.call("GET", &path, None).await.0,
        StatusCode::UNAUTHORIZED
    );
}

#[tokio::test]
async fn insight_trends_preserve_large_cents_and_reject_monthly_overflow() {
    let h = Harness::new().await;
    let mut alice = h.client("alice").await;
    let mut bob = h.client("bob").await;
    alice
        .entry(None, "2026-11-01", "90071992547409.92", "expense")
        .await;
    alice.entry(None, "2026-11-02", "0.01", "expense").await;
    let report = alice
        .call("GET", "/api/insights/trends?month=2026-11", None)
        .await
        .1;
    assert_eq!(
        report["months"][5]["category_spending_cents"],
        "9007199254740993"
    );
    assert_eq!(report["months"][5]["net_cents"], "-9007199254740993");
    bob.entry(None, "2026-11-01", "92233720368547758.07", "expense")
        .await;
    bob.entry(None, "2026-11-02", "0.01", "expense").await;
    assert_eq!(
        bob.call("GET", "/api/insights/trends?month=2026-11", None)
            .await
            .0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
}

#[tokio::test]
async fn category_spending_partitions_month_and_drills_into_owned_expenses() {
    let h = Harness::new().await;
    let mut alice = h.client("alice").await;
    let mut bob = h.client("bob").await;
    let food = classification_item(&mut alice, "category", "Groceries").await;
    let travel = classification_item(&mut alice, "category", "Travel").await;
    let unused = classification_item(&mut alice, "category", "Unused").await;
    let label_a = classification_item(&mut alice, "label", "Essential").await;
    let label_b = classification_item(&mut alice, "label", "Local").await;
    let first = alice.entry(None, "2026-11-01", "100.01", "expense").await;
    let last = alice.entry(None, "2026-11-30", "0.02", "expense").await;
    let train = alice.entry(None, "2026-11-15", "25", "expense").await;
    let income = alice.entry(None, "2026-11-15", "500", "income").await;
    alice.entry(None, "2026-11-20", "25", "expense").await;
    alice.entry(None, "2026-10-31", "999", "expense").await;
    alice.entry(None, "2026-12-01", "999", "expense").await;
    alice.entry(None, "2026-01-01", "500", "income").await;
    let foreign = bob.entry(None, "2026-11-01", "9999", "expense").await;
    let foreign_category = classification_item(&mut bob, "category", "Private category").await;
    classify(
        &mut bob,
        json!({"ids":[foreign],"action":"set_category","category_id":foreign_category}),
    )
    .await;
    classify(
        &mut alice,
        json!({"ids":[first,last,income],"action":"set_category","category_id":food}),
    )
    .await;
    classify(
        &mut alice,
        json!({"ids":[train],"action":"set_category","category_id":travel}),
    )
    .await;
    classify(
        &mut alice,
        json!({"ids":[first],"action":"add_labels","label_ids":[label_a,label_b]}),
    )
    .await;
    assert_eq!(
        alice
            .call(
                "PUT",
                &format!("/api/classification/{travel}"),
                Some(json!({"name":"Travel","color":"blue","archived":true}))
            )
            .await
            .0,
        StatusCode::NO_CONTENT
    );

    let (status, dashboard) = alice
        .call("GET", "/api/dashboard?month=2026-11", None)
        .await;
    assert_eq!(status, StatusCode::OK, "{dashboard}");
    let categories = dashboard["spending_categories"].as_array().unwrap();
    assert_eq!(categories.len(), 3); // Unused categories are not empty bars.
    assert!(categories.iter().all(|r| r["category"]["id"] != unused));
    assert_eq!(categories[0]["category"]["id"], food);
    assert_eq!(categories[0]["spending_cents"], "10003");
    assert_eq!(categories[0]["entry_count"], 2);
    assert_eq!(categories[0]["share_percent"], "66.7");
    assert_eq!(categories[1]["category"]["id"], travel);
    assert_eq!(categories[1]["category"]["archived"], true);
    assert_eq!(categories[2]["category"], Value::Null);
    assert_eq!(categories[2]["spending_cents"], "2500");
    assert_eq!(categories[2]["share_percent"], "16.7");
    let sum: i64 = categories
        .iter()
        .map(|r| {
            r["spending_cents"]
                .as_str()
                .unwrap()
                .parse::<i64>()
                .unwrap()
        })
        .sum();
    assert_eq!(sum.to_string(), dashboard["monthly"]["spending_cents"]);
    assert_eq!(sum, 15003);
    for row in categories {
        let filter = row["category"]["id"]
            .as_str()
            .map_or("uncategorized=true".into(), |id| {
                format!("category_ids={id}")
            });
        let path = format!(
            "/api/entries?start=2026-11-01&end=2026-11-30&entry_type=spending&{filter}&page_size=1"
        );
        let (status, entries) = alice.call("GET", &path, None).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(entries["totals"]["spending_cents"], row["spending_cents"]);
        assert_eq!(entries["totals"]["transaction_count"], row["entry_count"]);
        assert_eq!(entries["totals"]["income_cents"], "0");
    }
    let income = alice
        .call(
            "GET",
            &format!(
                "/api/entries?start=2026-11-01&end=2026-11-30&entry_type=income&category_ids={food}"
            ),
            None,
        )
        .await
        .1;
    assert_eq!(income["totals"]["income_cents"], "50000");
    assert_eq!(income["totals"]["spending_cents"], "0");
    assert_eq!(
        alice
            .call("GET", "/api/entries?entry_type=invalid", None)
            .await
            .0,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        alice
            .call(
                "GET",
                &format!("/api/entries?entry_type=spending&category_ids={foreign_category}"),
                None
            )
            .await
            .0,
        StatusCode::NOT_FOUND
    );
    let other = bob
        .call("GET", "/api/dashboard?month=2026-11", None)
        .await
        .1;
    assert_eq!(other["spending_categories"].as_array().unwrap().len(), 1);
    assert_eq!(
        other["spending_categories"][0]["category"]["id"],
        foreign_category
    );
    for month in ["2026-01", "2025-01"] {
        let empty = alice
            .call("GET", &format!("/api/dashboard?month={month}"), None)
            .await
            .1;
        assert_eq!(empty["spending_categories"], json!([]));
    }
    let max_date = alice.entry(None, "9999-12-31", "0.01", "expense").await;
    classify(
        &mut alice,
        json!({"ids":[max_date],"action":"set_category","category_id":food}),
    )
    .await;
    let maximum = alice
        .call("GET", "/api/dashboard?month=9999-12", None)
        .await
        .1;
    assert_eq!(maximum["spending_categories"][0]["spending_cents"], "1");
}

#[tokio::test]
async fn category_spending_preserves_cents_above_javascript_integer_precision() {
    let h = Harness::new().await;
    let mut alice = h.client("alice").await;
    alice
        .entry(None, "2026-11-01", "90071992547409.92", "expense")
        .await;
    alice.entry(None, "2026-11-02", "0.01", "expense").await;
    let (status, dashboard) = alice
        .call("GET", "/api/dashboard?month=2026-11", None)
        .await;
    assert_eq!(status, StatusCode::OK, "{dashboard}");
    assert_eq!(
        dashboard["spending_categories"][0]["spending_cents"],
        "9007199254740993"
    );
    assert_eq!(
        dashboard["spending_categories"][0]["share_percent"],
        "100.0"
    );
}

#[tokio::test]
async fn monthly_cutoff_and_overlapping_label_drills_reconcile() {
    let h = Harness::new().await;
    let mut alice = h.client("alice").await;
    let travel = classification_item(&mut alice, "label", "Travel").await;
    let dining = classification_item(&mut alice, "label", "Dining").await;
    let shared = alice.entry(None, "2026-12-10", "30", "expense").await;
    let late = alice.entry(None, "2026-12-28", "40", "expense").await;
    classify(
        &mut alice,
        json!({"ids":[shared],"action":"add_labels","label_ids":[travel,dining]}),
    )
    .await;
    classify(
        &mut alice,
        json!({"ids":[late],"action":"add_labels","label_ids":[travel]}),
    )
    .await;
    for (day, total) in [(25, "3000"), (31, "7000")] {
        let (_, plan) = alice
            .call(
                "GET",
                &format!("/api/budgets/2026-12?as_of=2026-12-{day}"),
                None,
            )
            .await;
        assert_eq!(plan["spending_cents"], total);
    }
    let (_, overview) = alice
        .call("GET", "/api/dashboard?month=2026-12", None)
        .await;
    assert_eq!(overview["monthly"]["spending_cents"], "7000");
    for (ids, page, expected) in [
        (dining.clone(), 1, "3000"),
        (travel.clone(), 1, "7000"),
        (format!("{travel},{dining}"), 2, "7000"),
    ] {
        let (_,ledger)=alice.call("GET",&format!("/api/entries?start=2026-12-01&end=2026-12-31&entry_type=spending&label_ids={ids}&label_match=any&page_size=1&page={page}"),None).await;
        assert_eq!(ledger["totals"]["spending_cents"], expected);
        assert_eq!(
            ledger["entries"][0]["amount_cents"],
            if page == 2 || ids == dining {
                "-3000"
            } else {
                "-4000"
            }
        );
    }
}
