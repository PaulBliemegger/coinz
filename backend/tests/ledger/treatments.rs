use super::*;

async fn patch(client: &mut Client, id: &str, change: Value) -> StatusCode {
    client
        .call("PATCH", &format!("/api/transactions/{id}"), Some(change))
        .await
        .0
}

#[tokio::test]
async fn single_transfer_legs_stay_visible_but_never_fund_or_spend_the_plan() {
    let h = Harness::new().await;
    let mut alice = h.client("alice").await;
    let mut bob = h.client("bob").await;
    let source = alice.source("Card").await;
    let csv = "date,description,amount,external_id\n2026-03-04,Moving money,-25.34,a\n";
    import_ok(&mut alice, &source, csv, json!([])).await;
    let ledger = "/api/entries?start=2026-03-01&end=2026-03-31";
    let rows = alice.call("GET", ledger, None).await.1;
    let leg = rows["entries"][0]["id"].as_str().unwrap();
    let mark = json!({"field":"transfer","value":true});
    assert_eq!(
        patch(&mut bob, leg, mark.clone()).await,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        patch(&mut alice, leg, mark.clone()).await,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        import_ok(&mut alice, &source, csv, json!([])).await["known"],
        1
    );
    let mut inbound = entry(None, "2026-03-05", "31", "income");
    inbound["is_transfer"] = json!(true);
    let credit = alice
        .call("POST", "/api/transactions", Some(inbound))
        .await
        .1["id"]
        .clone();
    let salary = alice.entry(None, "2026-03-06", "42", "income").await;
    alice.entry(None, "2026-03-07", "6", "expense").await;
    let rows = alice.call("GET", ledger, None).await.1;
    assert_eq!(rows["entries"].as_array().unwrap().len(), 4);
    assert_eq!(rows["entries"][3]["is_transfer"], true);
    let dash = alice
        .call("GET", "/api/dashboard?month=2026-03", None)
        .await
        .1;
    let summary = alice
        .call("GET", "/api/summary?month=2026-03", None)
        .await
        .1;
    for totals in [&rows["totals"], &dash["monthly"], &summary] {
        assert_eq!(totals["income_cents"], "4200");
        assert_eq!(totals["spending_cents"], "600");
        assert_eq!(totals["net_cents"], "3600");
    }
    let plan = alice
        .call("GET", "/api/budgets/2026-03?as_of=2026-03-31", None)
        .await
        .1;
    assert_eq!(plan["recorded_income_cents"], "4200");
    assert_eq!(plan["spending_cents"], "600");
    assert_eq!(plan["receipts"].as_array().unwrap().len(), 1);
    let mut draft = json!({"revision":0,"categories":[],"savings":"0","income":[{"name":"Job","amount":"42","complete":false,"transaction_ids":[credit]}]});
    let path = "/api/budgets/2026-03";
    assert_eq!(
        alice.call("PUT", path, Some(draft.clone())).await.0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    draft["income"][0]["transaction_ids"] = json!([salary]);
    assert_eq!(alice.call("PUT", path, Some(draft)).await.0, StatusCode::OK);
    assert_eq!(
        patch(&mut alice, &salary, mark).await,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    let snapshot = backup::export(&mut alice).await;
    let replacement = backup::preview(&mut bob, &snapshot).await;
    assert_eq!(
        bob.call("POST", "/api/backup/restore", Some(replacement))
            .await
            .0,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        bob.call("GET", ledger, None).await.1["totals"],
        rows["totals"]
    );
    assert_eq!(
        patch(&mut alice, leg, json!({"field":"transfer","value":false})).await,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        alice.call("GET", ledger, None).await.1["totals"]["spending_cents"],
        "3134"
    );
}

#[tokio::test]
async fn refunds_follow_the_purchase_category_in_the_month_received_and_keep_links_safe() {
    let h = Harness::new().await;
    let mut alice = h.client("alice").await;
    let mut bob = h.client("bob").await;
    let buy = alice.entry(None, "2026-01-15", "100", "expense").await;
    let refund = alice.entry(None, "2026-02-01", "40", "income").await;
    let other = alice.entry(None, "2026-02-02", "60", "income").await;
    let foreign = bob.entry(None, "2026-01-01", "100", "expense").await;
    let link = |id: &str| json!({"field":"refund","value":id});
    assert_eq!(
        patch(&mut alice, &refund, link(&foreign)).await,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        patch(&mut alice, &refund, link(&buy)).await,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        patch(&mut alice, &other, link(&buy)).await,
        StatusCode::NO_CONTENT
    );
    let impact = alice
        .call(
            "POST",
            PREVIEW,
            Some(json!({"ids":[buy,refund,other],"is_transfer":true})),
        )
        .await
        .1;
    assert_eq!(impact["blocked"], 3);
    assert_eq!(impact["affected_entries"], 0);
    let category = classification_item(&mut alice, "category", "Clothing").await;
    classify(
        &mut alice,
        json!({"ids":[buy],"action":"set_category","category_id":category}),
    )
    .await;
    let jan = alice
        .call("GET", "/api/dashboard?month=2026-01", None)
        .await
        .1;
    let feb = alice
        .call("GET", "/api/dashboard?month=2026-02", None)
        .await
        .1;
    assert_eq!(jan["monthly"]["spending_cents"], "10000");
    assert_eq!(feb["monthly"]["spending_cents"], "-10000");
    assert_eq!(feb["monthly"]["income_cents"], "0");
    assert_eq!(feb["monthly"]["net_cents"], "10000");
    assert_eq!(feb["yearly"]["spending_cents"], "0");
    assert_eq!(feb["spending_categories"][0]["category"]["id"], category);
    let filter =
        format!("/api/entries?entry_type=spending&start=2026-02-01&category_ids={category}");
    let rows = alice.call("GET", &filter, None).await.1;
    assert_eq!(rows["totals"]["spending_cents"], "-10000");
    assert_eq!(rows["entries"][0]["purchase_id"], buy);
    assert_eq!(rows["entries"][0]["category"]["id"], category);
    let plan = alice
        .call("GET", "/api/budgets/2026-02?as_of=2026-02-01", None)
        .await
        .1;
    assert_eq!(plan["spending_cents"], "-4000");
    assert_eq!(plan["recorded_income_cents"], "0");
    assert_eq!(plan["receipts"], json!([]));
    let trends = alice
        .call(
            "GET",
            &format!("/api/insights/trends?year=2026&category_id={category}"),
            None,
        )
        .await
        .1;
    assert_eq!(trends["months"][1]["category_spending_cents"], "-10000");
    let split = alice
        .call(
            "GET",
            "/api/insights/split?month=2026-02&as_of=2026-03-01&average_months=2026-02",
            None,
        )
        .await
        .1;
    assert_eq!(split["average_total_cents"], "-10000", "{split}");
    assert_eq!(split["average"][0]["amount_cents"], "-10000");
    for (id, change) in [
        (&buy, json!({"field":"transfer","value":true})),
        (&refund, json!({"field":"date","value":"2026-01-14"})),
        (
            &buy,
            json!({"field":"amount","value":"99.99","kind":"expense"}),
        ),
        (
            &other,
            json!({"field":"amount","value":"60.01","kind":"income"}),
        ),
    ] {
        assert_eq!(
            patch(&mut alice, id, change).await,
            StatusCode::UNPROCESSABLE_ENTITY
        );
    }
    assert_eq!(
        alice
            .call("DELETE", &format!("/api/transactions/{buy}"), None)
            .await
            .0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    let file = backup::export(&mut alice).await;
    let input = backup::preview(&mut bob, &file).await;
    assert_eq!(
        bob.call("POST", "/api/backup/restore", Some(input)).await.0,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        bob.call("GET", "/api/dashboard?month=2026-02", None)
            .await
            .1["monthly"],
        feb["monthly"]
    );
    for id in [&refund, &other] {
        assert_eq!(
            patch(&mut alice, id, json!({"field":"refund","value":null})).await,
            StatusCode::NO_CONTENT
        );
    }
    assert_eq!(
        alice
            .call("DELETE", &format!("/api/transactions/{buy}"), None)
            .await
            .0,
        StatusCode::NO_CONTENT
    );
}

const PREVIEW: &str = "/api/transactions/transfer-preview";
const APPLY: &str = "/api/transactions/transfer";

async fn transfer(client: &mut Client, mut input: Value) -> Value {
    let (status, preview) = client.call("POST", PREVIEW, Some(input.clone())).await;
    assert_eq!(status, StatusCode::OK, "{preview}");
    input["token"] = preview["token"].clone();
    assert_eq!(
        client.call("POST", APPLY, Some(input)).await.0,
        StatusCode::NO_CONTENT
    );
    preview
}

#[tokio::test]
async fn monthly_import_bulk_transfers_preserve_recorded_plan_and_bank_evidence() {
    let h = Harness::new().await;
    let mut alice = h.client("alice").await;
    let mut bob = h.client("bob").await;
    let source = alice.source("Card").await;
    let csv = "date,description,amount,external_id\n2026-03-01,Salary,3000,a\n2026-03-02,Interest,5,b\n2026-03-03,Rent,-1000,c\n2026-03-04,Groceries,-200,d\n2026-03-05,Transfer,-150,e\n2026-03-06,Transfer,150,f\n2026-03-07,Savings,-500,g\n";
    let import = import_ok(&mut alice, &source, csv, json!([])).await;
    let ledger = "/api/entries?start=2026-03-01&end=2026-03-31";
    let rows = alice.call("GET", ledger, None).await.1;
    let id = |i: usize| rows["entries"][i]["id"].clone();
    let groceries = classification_item(&mut alice, "category", "Food").await;
    classify(
        &mut alice,
        json!({"ids":[id(3)],"action":"set_category","category_id":groceries}),
    )
    .await;
    let draft = json!({"revision":0,"categories":[],"savings":"500","income":[{"name":"Job","amount":"3000","complete":false,"transaction_ids":[id(6)]}]});
    assert_eq!(
        alice
            .call("PUT", "/api/budgets/2026-03", Some(draft))
            .await
            .0,
        StatusCode::OK
    );
    let mut input = json!({"ids":[id(0),id(1),id(2),id(6)],"is_transfer":true});
    assert_eq!(
        bob.call("POST", PREVIEW, Some(input.clone())).await.0,
        StatusCode::NOT_FOUND
    );
    let provenance = format!("/api/transactions/{}/provenance", id(0).as_str().unwrap());
    let original = alice.call("GET", &provenance, None).await.1;
    assert_eq!(original.as_array().unwrap().len(), 1);
    let before = alice.call("POST", PREVIEW, Some(input.clone())).await.1;
    assert_eq!(before["affected_entries"], 3);
    assert_eq!(before["blocked"], 1);
    assert_eq!(before["income_delta_cents"], "-15000");
    assert_eq!(before["spending_delta_cents"], "-65000");
    assert_eq!(before["net_delta_cents"], "50000");
    input["token"] = before["token"].clone();
    assert_eq!(
        patch(
            &mut alice,
            id(2).as_str().unwrap(),
            json!({"field":"transfer","value":true})
        )
        .await,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        alice.call("POST", APPLY, Some(input.clone())).await.0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    assert_eq!(
        alice.call("GET", ledger, None).await.1["entries"][0]["is_transfer"],
        false
    );
    let impact = transfer(&mut alice, input).await;
    assert_eq!(impact["already_correct"], 1);
    assert_eq!(impact["affected_entries"], 2);
    let plan = alice
        .call("GET", "/api/budgets/2026-03?as_of=2026-03-31", None)
        .await
        .1;
    assert_eq!(alice.call("GET", &provenance, None).await.1, original);
    assert_eq!(plan["recorded_income_cents"], "300500");
    assert_eq!(plan["spending_cents"], "120000");
    assert_eq!(plan["from_recorded_cents"], "130500");
    assert_eq!(plan["pending_income_cents"], "0");
    for (mark, spending) in [(true, "100000"), (false, "120000")] {
        transfer(&mut alice, json!({"ids":[id(3)],"is_transfer":mark})).await;
        let result = alice.call("GET", ledger, None).await.1;
        assert_eq!(result["totals"]["spending_cents"], spending);
        assert_eq!(result["entries"][3]["category"]["id"], groceries);
    }
    assert_eq!(
        import_ok(&mut alice, &source, csv, json!([])).await["known"],
        7
    );
    let result = alice.call("GET", ledger, None).await.1;
    assert_eq!(result["entries"].as_array().unwrap().len(), 7);
    assert_eq!(result["totals"]["income_cents"], "300500");
    assert_eq!(result["totals"]["net_cents"], "180500");
    let history = format!(
        "/api/imports/history/{}",
        import["batch_id"].as_str().unwrap()
    );
    assert_eq!(alice.call("GET", &history, None).await.1["edited"], 5);
}
