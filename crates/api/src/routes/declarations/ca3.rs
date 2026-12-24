use axum::http::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::testing::TestApp;

async fn business(pool: PgPool, start: &str) -> TestApp {
    let app = TestApp::new(pool);

    app.set_business_dates(json!({"business_start":"2022-01-01","vat_liability":{"from":start}}))
        .await;

    app
}

async fn declaration(app: &TestApp, period: &str) -> String {
    let (status, body) = app.json("POST", "/api/declarations", &json!({"period":period})).await;

    assert_eq!(status, StatusCode::OK, "{body}");

    let rows = &body["declarations"];

    assert_eq!(rows[0]["authority"], "tva");

    format!("/api/declarations/{}", rows[0]["id"])
}

async fn sales(app: &TestApp, period: &str) -> Value {
    let uri = declaration(app, period).await;
    let (status, body) = app.get(&format!("{uri}/sales")).await;

    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["period"], period);

    body
}

async fn invoice(app: &TestApp, reference: &str, issue: &str, vat: &str, gross: &str) -> String {
    let body = json!({"source":"Orbit","customer":"Lodge","activity":"Design","reference":reference,
        "issue_date":issue,"due_date":"2025-06-30",
        "lines":[{"description":"Frame","net":"100","vat":vat}],
        "net":"100","vat":vat,"gross":gross});

    let created = app.create("/api/invoices", &body).await;

    format!("/api/invoices/{}", created["id"])
}

fn receipt(date: &str, net: &str, vat: &str, gross: &str) -> Value {
    json!({"collection_date":date,"customer":"Lodge","activity":"Design","origin":"Store","nature":"Sale",
        "payment_method":"Card","net":net,"vat":vat,"gross":gross})
}

async fn revise(app: &TestApp, uri: &str, facts: Value) {
    let (status, body) = app.json("PATCH", &format!("{uri}/sale"), &facts).await;

    assert_eq!(status, StatusCode::OK, "{body}");
}

fn field<'a>(draft: &'a Value, code: &str) -> &'a Value {
    draft["fields"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["field"] == code)
        .unwrap()
}

#[sqlx::test(migrator = "acebau_database::MIGRATOR")]
async fn ca3_delivery_precedes_collection_and_keeps_a_single_charge(pool: PgPool) {
    let app = business(pool, "2025-04-15").await;

    let earlier = app
        .create("/api/receipts", &receipt("2025-04-30", "80", "0", "80"))
        .await;

    revise(
        &app,
        &format!("/api/receipts/{}", earlier["id"]),
        json!({"sale_date":"2025-04-14"}),
    )
    .await;

    let uri = invoice(&app, "G1", "2025-04-16", "20", "120").await;

    revise(&app, &uri, json!({"sale_date":"2025-04-15","supply":"goods"})).await;

    let april = sales(&app, "2025-04-01").await;

    assert_eq!(april["review"], json!([]));
    assert_eq!(april["fields"].as_array().unwrap().len(), 2);
    assert_eq!(april["vat_due"], "20");
    assert_eq!(field(&april, "A1")["amount"], "100");
    assert_eq!(field(&april, "A1")["vat"], Value::Null);

    let standard = field(&april, "08");

    assert_eq!(standard["amount"], "100");
    assert_eq!(standard["vat"], "20");
    assert_eq!(
        standard["activities"],
        json!([{"activity":"Design","net":"100","vat":"20",
        "lines":[{"tax_date":"2025-04-15","source":{"invoice_id":1,"receipt_id":null},
        "receipt_id":null,"net":"100","vat":"20"}]}])
    );

    for key in ["first", "second"] {
        let payment = json!({"new":{"key":key,"receipt":receipt("2025-05-01","50","10","60")}});

        assert_eq!(
            app.json("POST", &format!("{uri}/payments"), &payment).await.0,
            StatusCode::OK
        );
    }

    assert_eq!(sales(&app, "2025-04-01").await, april);
    assert_eq!(sales(&app, "2025-05-01").await["fields"], json!([]));

    let detail = app.get(&declaration(&app, "2025-04-01").await).await.1;

    assert_eq!(detail["current"]["receipts"].as_array().unwrap().len(), 2);
}

#[sqlx::test(migrator = "acebau_database::MIGRATOR")]
async fn ca3_advances_reduce_only_the_balance_due_on_delivery_or_debit(pool: PgPool) {
    let app = business(pool, "2025-03-01").await;

    for (reference, facts) in [
        ("G", json!({"sale_date":"2025-05-01","supply":"goods"})),
        (
            "D",
            json!({"sale_date":"2025-04-25","supply":"services","service_timing":"debits","debit_date":"2025-05-02"}),
        ),
        (
            "C",
            json!({"sale_date":"2025-04-25","supply":"services","service_timing":"collection"}),
        ),
    ] {
        let uri = invoice(&app, reference, "2025-04-20", "20", "120").await;

        revise(&app, &uri, facts).await;

        for (date, net, vat, gross) in [("2025-04-24", "25", "5", "30"), ("2025-06-02", "75", "15", "90")] {
            let payment = json!({"new":{"key":format!("{reference}-{date}"),"receipt":receipt(date,net,vat,gross)}});
            let (status, body) = app.json("POST", &format!("{uri}/payments"), &payment).await;

            assert_eq!(status, StatusCode::OK, "{body}");
        }
    }

    for (period, net, vat, count) in [
        ("2025-04-01", "75", "15", 3),
        ("2025-05-01", "150", "30", 2),
        ("2025-06-01", "75", "15", 1),
    ] {
        let draft = sales(&app, period).await;
        let standard = field(&draft, "08");
        let lines = standard["activities"][0]["lines"].as_array().unwrap();

        assert_eq!(draft["review"], json!([]));
        assert_eq!(draft["vat_due"], vat);
        assert_eq!(standard["amount"], net);
        assert_eq!(lines.len(), count);
        assert!(
            lines
                .iter()
                .all(|l| l["receipt_id"].is_null() == (period == "2025-05-01"))
        );
    }
}

#[sqlx::test(migrator = "acebau_database::MIGRATOR")]
async fn ca3_places_documented_cross_border_sales_in_their_own_month(pool: PgPool) {
    let app = business(pool, "2025-03-01").await;

    let goods = json!({"sale_date":"2025-04-28","supply":"goods","zero_vat_reason":"intra_community_supply",
        "evidence":"Dispatch R2 to Belgium, buyer VAT ID checked, statement filed"});

    for (reference, issue) in [("A", "2025-04-29"), ("B", "2025-05-02"), ("C", "2025-05-23")] {
        let uri = invoice(&app, reference, issue, "0", "100").await;

        revise(&app, &uri, goods.clone()).await;
    }

    let mut entry = receipt("2025-05-03", "60", "0", "60");

    entry["customer"] = json!("Studio, Brussels");

    let created = app.create("/api/receipts", &entry).await;
    let uri = format!("/api/receipts/{}", created["id"]);

    revise(&app, &uri, json!({"sale_date":"2025-04-29","supply":"services"})).await;

    let draft = sales(&app, "2025-04-01").await;

    assert_eq!(draft["review"][0]["issue"], json!({"facts":"missing_reason"}));
    assert_eq!(draft["fields"].as_array().unwrap().len(), 1);
    assert_eq!(field(&draft, "F2")["amount"], "100");
    revise(&app, &uri, json!({"zero_vat_reason":"service_outside_france"})).await;
    assert_eq!(
        sales(&app, "2025-04-01").await["review"][0]["issue"],
        json!({"facts":"missing_evidence"})
    );
    revise(
        &app,
        &uri,
        json!({"evidence":"B2B contract R4 establishes service taxable in Belgium"}),
    )
    .await;

    let april = sales(&app, "2025-04-01").await;

    assert_eq!(april["review"], json!([]));
    assert_eq!(april["vat_due"], "0");
    assert_eq!(field(&april, "E2")["amount"], "60");
    assert_eq!(
        field(&april, "E2")["activities"][0]["lines"][0]["source"]["receipt_id"],
        created["id"]
    );

    let may = sales(&app, "2025-05-01").await;

    assert_eq!(may["fields"].as_array().unwrap().len(), 1);

    let f2 = field(&may, "F2");

    assert_eq!(f2["amount"], "200");

    let lines = &f2["activities"][0]["lines"];

    assert_eq!(lines[0]["tax_date"], "2025-05-02");
    assert_eq!(lines[1]["tax_date"], "2025-05-15");
}

#[sqlx::test(migrator = "acebau_database::MIGRATOR")]
async fn ca3_reviews_undated_intra_community_sales_through_the_deadline_month(pool: PgPool) {
    let app = business(pool, "2025-03-01").await;
    let mut entry = receipt("2025-04-28", "100", "0", "100");
    let created = app.create("/api/receipts", &entry).await;
    let uri = format!("/api/receipts/{}", created["id"]);

    revise(
        &app,
        &uri,
        json!({"sale_date":"2025-04-28","supply":"goods","zero_vat_reason":"intra_community_supply",
            "evidence":"Dispatch R2 to Belgium, buyer VAT ID checked, statement filed"}),
    )
    .await;

    for month in ["2025-04-01", "2025-05-01"] {
        let draft = sales(&app, month).await;

        assert_eq!(draft["fields"], json!([]));
        assert_eq!(draft["review"][0]["issue"], "missing_invoice_date", "{month}");
        assert_eq!(draft["review"][0]["source"]["receipt_id"], created["id"]);
    }

    entry["issue_date"] = json!("2025-04-20");
    app.create(
        &format!("{uri}/corrections"),
        &json!({"receipt":entry,"reason":"Found advance invoice"}),
    )
    .await;

    let may = sales(&app, "2025-05-01").await;

    assert_eq!(may["review"][0]["issue"], "missing_invoice_date");
    assert_eq!(may["fields"], json!([]));

    entry["issue_date"] = json!("2025-05-02");
    app.create(
        &format!("{uri}/corrections"),
        &json!({"receipt":entry,"reason":"Confirmed invoice date"}),
    )
    .await;

    let april = sales(&app, "2025-04-01").await;
    let may = sales(&app, "2025-05-01").await;

    assert_eq!(april["review"], json!([]));
    assert_eq!(april["fields"], json!([]));
    assert_eq!(may["review"], json!([]));
    assert_eq!(field(&may, "F2")["amount"], "100");
}

#[sqlx::test(migrator = "acebau_database::MIGRATOR")]
async fn ca3_rounds_after_combining_activities_and_keeps_filed_receipts(pool: PgPool) {
    let app = business(pool, "2024-01-01").await;
    let entry = receipt("2024-04-23", "1.25", "0.25", "1.50");

    for activity in ["Studio", "Store"] {
        let mut item = entry.clone();

        item["activity"] = json!(activity);

        let created = app.create("/api/receipts", &item).await;

        revise(
            &app,
            &format!("/api/receipts/{}", created["id"]),
            json!({"sale_date":"2024-04-23","supply":"services","service_timing":"collection"}),
        )
        .await;
    }

    let april = sales(&app, "2024-04-01").await;
    let standard = field(&april, "08");

    assert_eq!(standard["amount"], "3");
    assert_eq!(april["vat_due"], "1");
    assert_eq!(standard["activities"][1]["activity"], "Studio");
    assert_eq!(standard["activities"][0]["net"], "1.25");
    assert_eq!(standard["activities"][1]["vat"], "0.25");

    let uri = declaration(&app, "2024-04-01").await;

    app.create(
        &format!("{uri}/filing"),
        &json!({"filing_date":"2024-05-10","amount":"1","figures":[{"field":"08","amount":"3"}]}),
    )
    .await;

    let filed = app.get(&uri).await.1;
    let id = &filed["filed"]["receipts"][0]["id"];

    let mut correction = receipt(
        "2024-04-23",
        "1.24999999999999999999",
        "0.249999999999999999998",
        "1.499999999999999999988",
    );
    correction["activity"] = json!("Studio");
    app.create(
        &format!("/api/receipts/{id}/corrections"),
        &json!({"receipt":correction,"reason":"Corrected amount"}),
    )
    .await;

    let current = sales(&app, "2024-04-01").await;

    assert_eq!(field(&current, "08")["amount"], "2");
    assert_eq!(current["vat_due"], "0");

    let reopened = app.get(&uri).await.1;

    assert_eq!(reopened["filed"], filed["filed"]);
    assert_eq!(reopened["sources_changed"], true);
}

#[sqlx::test(migrator = "acebau_database::MIGRATOR")]
async fn ca3_flags_conflicting_dates_credit_notes_and_unconfirmed_rates(pool: PgPool) {
    let app = business(pool, "2025-04-15").await;
    let goods = json!({"sale_date":"2025-04-15","supply":"goods"});
    let uri = invoice(&app, "R1", "2025-04-15", "20", "120").await;

    revise(&app, &uri, goods.clone()).await;

    let note = json!({"reference":"C1","issue_date":"2025-05-01","net":"10","vat":"2","gross":"12"});

    assert_eq!(
        app.json("POST", &format!("{uri}/credits"), &note).await.0,
        StatusCode::OK
    );

    let mixed = json!({"source":"Orbit","customer":"Lodge","activity":"Design","reference":"R2",
         "issue_date":"2025-04-15","due_date":"2025-06-30",
         "lines":[{"description":"Frame","net":"50","vat":"5"},{"description":"Base","net":"50","vat":"15"}],
         "net":"100","vat":"20","gross":"120"});

    let created = app.create("/api/invoices", &mixed).await;

    revise(&app, &format!("/api/invoices/{}", created["id"]), goods.clone()).await;

    let mut conflicting = receipt("2025-04-22", "25", "5", "30");

    conflicting["vat_date"] = json!("2025-05-02");

    for entry in [
        receipt("2025-04-20", "19.99", "4.00", "23.99"),
        conflicting,
        receipt("2025-04-14", "10", "2", "12"),
    ] {
        let created = app.create("/api/receipts", &entry).await;

        revise(&app, &format!("/api/receipts/{}", created["id"]), goods.clone()).await;
    }

    app.create("/api/receipts", &receipt("2025-04-30", "20", "4", "24"))
        .await;

    let april = sales(&app, "2025-04-01").await;

    let issues = april["review"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["issue"].clone())
        .collect::<Vec<_>>();

    assert_eq!(april["fields"], json!([]));
    assert_eq!(issues.len(), 6);
    assert_eq!(issues.iter().filter(|issue| *issue == "unconfirmed_rate").count(), 2);

    for issue in [
        json!("credit_note"),
        json!("conflicting_date"),
        json!("before_liability"),
        json!({"facts":"missing_sale_date"}),
    ] {
        assert!(issues.contains(&issue), "{april}");
    }

    let may = sales(&app, "2025-05-01").await;

    assert_eq!(may["review"].as_array().unwrap().len(), 2);
    assert_eq!(may["fields"], json!([]));
}

#[sqlx::test(migrator = "acebau_database::MIGRATOR")]
async fn ca3_distinguishes_unverified_forms_and_urssaf_from_empty_returns(pool: PgPool) {
    let app = business(pool, "2023-01-01").await;

    let created = app
        .create("/api/receipts", &receipt("2023-04-30", "20", "4", "24"))
        .await;

    revise(
        &app,
        &format!("/api/receipts/{}", created["id"]),
        json!({"sale_date":"2023-04-30","supply":"goods"}),
    )
    .await;

    let draft = sales(&app, "2023-04-01").await;

    assert_eq!(draft["fields"], json!([]));
    assert_eq!(draft["vat_due"], Value::Null);
    assert_eq!(draft["review"][0]["issue"], "unsupported_period");
    assert_eq!(sales(&app, "2025-04-01").await["vat_due"], "0");

    let mut early = purchase("Old");

    early["deduction_month"] = json!("2023-04-01");
    early["original_month"] = json!("2023-04-01");

    documented(&app, &early).await;

    let draft = purchases(&app, &declaration(&app, "2023-04-01").await).await;

    assert_eq!(draft["deductible_vat"], Value::Null);
    assert_eq!(draft["review"][0]["issue"], "unsupported_period");

    let rows = app.get("/api/declarations").await.1;

    let id = &rows
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["authority"] == "urssaf")
        .unwrap()["id"];

    assert_eq!(
        app.get(&format!("/api/declarations/{id}/purchases")).await.0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        app.get(&format!("/api/declarations/{id}/sales")).await.0,
        StatusCode::NOT_FOUND
    );
}

#[sqlx::test(migrator = "acebau_database::MIGRATOR")]
async fn ca3_retains_totals_beyond_a_single_amount(pool: PgPool) {
    let app = business(pool, "2026-01-01").await;

    let entry = receipt(
        "2026-01-23",
        "40000000000000000000000000000",
        "8000000000000000000000000000",
        "48000000000000000000000000000",
    );

    for _ in 0..2 {
        let created = app.create("/api/receipts", &entry).await;

        revise(
            &app,
            &format!("/api/receipts/{}", created["id"]),
            json!({"sale_date":"2026-01-23","supply":"goods"}),
        )
        .await;
    }

    let january = sales(&app, "2026-01-01").await;
    let standard = field(&january, "08");

    assert_eq!(standard["amount"], "80000000000000000000000000000");
    assert_eq!(standard["activities"][0]["net"], standard["amount"]);
    assert_eq!(january["vat_due"], "16000000000000000000000000000");
}

#[sqlx::test(migrator = "acebau_database::MIGRATOR")]
async fn ca3_goods_advances_before_2023_leave_the_full_base_at_delivery(pool: PgPool) {
    let app = business(pool, "2022-01-01").await;
    let uri = invoice(&app, "G2", "2024-01-02", "20", "120").await;
    let advance = json!({"new":{"key":"deposit","receipt":receipt("2022-12-30","25","5","30")}});

    revise(&app, &uri, json!({"sale_date":"2024-01-02","supply":"goods"})).await;
    assert_eq!(
        app.json("POST", &format!("{uri}/payments"), &advance).await.0,
        StatusCode::OK
    );

    let january = sales(&app, "2024-01-01").await;

    assert_eq!(field(&january, "08")["amount"], "100");
    assert_eq!(january["vat_due"], "20");
}

fn purchase(reference: &str) -> Value {
    json!({
        "supplier":"Lodge","reference":reference,"issue_date":"2024-12-10","payment_date":"2024-12-18",
        "activity":"Design","category":"Supplies","payment_method":"Card",
        "net":"50","vat":"10","other_taxes":"0","gross":"60","professional_share":"1",
        "vat_status":"retained","retained_vat":"10","vat_box":"20",
        "original_month":"2025-04-01","deduction_month":"2025-04-01"
    })
}

async fn documented(app: &TestApp, payment: &Value) -> Value {
    let entry = app.create("/api/purchases", payment).await;
    let path = format!("/api/purchases/{}/evidence", entry["id"]);
    let (status, proof) = app.upload("POST", &path, "proof.pdf", b"%PDF-1.7").await;

    assert_eq!(status, StatusCode::CREATED, "{proof}");

    entry
}

async fn document_omission(app: &TestApp, uri: &str, mut payment: Value) {
    assert_eq!(
        app.upload("POST", &format!("{uri}/evidence"), "proof.pdf", b"%PDF-1.7")
            .await
            .0,
        StatusCode::CREATED
    );

    payment["deduction_month"] = json!("2025-05-01");
    payment["catch_up_reason"] = json!("Invoice left out of April");

    app.create(
        &format!("{uri}/corrections"),
        &json!({"reason":"Proof received","purchase":payment}),
    )
    .await;
}

async fn purchases(app: &TestApp, uri: &str) -> Value {
    let (status, body) = app.get(&format!("{uri}/purchases")).await;

    assert_eq!(status, StatusCode::OK, "{body}");

    body
}

#[sqlx::test(migrator = "acebau_database::MIGRATOR")]
async fn ca3_first_eligibility_and_omissions_use_distinct_fields(pool: PgPool) {
    let app = business(pool, "2024-01-01").await;
    let april = declaration(&app, "2025-04-01").await;
    let ordinary = documented(&app, &purchase("A")).await;

    for (reference, activity) in [("B", json!("Design")), ("C", Value::Null)] {
        let mut equipment = purchase(reference);

        equipment["activity"] = activity;
        equipment["vat_box"] = json!("19");
        equipment["professional_share"] = json!("0.5");
        equipment["retained_vat"] = json!("4.25");

        documented(&app, &equipment).await;
    }

    let mut omission = purchase("D");

    omission["original_month"] = json!("2025-02-01");
    omission["catch_up_reason"] = json!("Invoice left out");

    documented(&app, &omission).await;

    let draft = purchases(&app, &april).await;

    assert_eq!(draft["review"][0]["issue"], "unconfirmed_omission");
    assert_eq!(draft["fields"].as_array().unwrap().len(), 2);
    assert_eq!(draft["deductible_vat"], "19");

    let equipment = field(&draft, "19");

    assert_eq!(equipment["amount"], "9");
    assert_eq!(equipment["activities"][0]["vat"], "4.25");
    assert_eq!(equipment["activities"][1]["activity"], Value::Null);
    assert_eq!(equipment["activities"][1]["lines"][0]["professional_share"], "0.5");

    let supplies = field(&draft, "20");
    let line = &supplies["activities"][0]["lines"][0];

    assert_eq!(supplies["amount"], "10");
    assert_eq!(line["purchase_id"], ordinary["id"]);
    assert_eq!(line["original_month"], "2025-04-01");
    assert_eq!(line["payment_date"], "2024-12-18");
    assert!(line["evidence_id"].is_number());

    let february = declaration(&app, "2025-02-01").await;

    app.create(
        &format!("{february}/filing"),
        &json!({"filing_date":"2025-03-20","amount":"0","figures":[]}),
    )
    .await;
    app.create(
        &format!("{april}/filing"),
        &json!({"filing_date":"2025-05-20","amount":"-29","figures":[
            {"field":"19","amount":"9"},{"field":"20","amount":"10"},{"field":"21","amount":"10"}
        ]}),
    )
    .await;

    let prepared = purchases(&app, &april).await;
    let adjustment = field(&prepared, "21");
    let line = &adjustment["activities"][0]["lines"][0];

    assert_eq!(prepared["review"], json!([]));
    assert_eq!(prepared["deductible_vat"], "29");
    assert_eq!(adjustment["amount"], "10");
    assert_eq!(line["original_filing_date"], "2025-03-20");
    assert_eq!(line["catch_up_reason"], "Invoice left out");
}

#[sqlx::test(migrator = "acebau_database::MIGRATOR")]
async fn ca3_unresolved_purchases_stay_visible_without_inflating_deductions(pool: PgPool) {
    let app = business(pool, "2024-01-01").await;
    let april = declaration(&app, "2025-04-01").await;
    let mut unreviewed = purchase("A");

    for status in ["pending", "excluded"] {
        unreviewed["reference"] = json!(status);
        unreviewed["vat_status"] = json!(status);
        unreviewed["retained_vat"] = json!("0");
        unreviewed["vat_box"] = Value::Null;
        unreviewed["original_month"] = Value::Null;
        unreviewed["deduction_month"] = Value::Null;

        app.create("/api/purchases", &unreviewed).await;
    }

    app.create("/api/purchases", &purchase("B")).await;

    let draft = purchases(&app, &april).await;

    assert_eq!(draft["fields"], json!([]));
    assert_eq!(draft["deductible_vat"], "0");
    assert_eq!(draft["review"].as_array().unwrap().len(), 2);
    assert_eq!(draft["review"][0]["issue"], "pending");
    assert_eq!(draft["review"][1]["issue"], "missing_evidence");
}

#[sqlx::test(migrator = "acebau_database::MIGRATOR")]
async fn ca3_corrections_never_claim_a_filed_purchase_again(pool: PgPool) {
    let app = business(pool, "2024-01-01").await;
    let april = declaration(&app, "2025-04-01").await;
    let may = declaration(&app, "2025-05-01").await;
    let mut payment = purchase("A");
    let entry = documented(&app, &payment).await;

    app.create(
        &format!("{april}/filing"),
        &json!({"filing_date":"2025-05-20","amount":"-10","figures":[{"field":"20","amount":"10"}]}),
    )
    .await;

    payment["deduction_month"] = json!("2025-05-01");
    payment["catch_up_reason"] = json!("Moved to May");

    app.create(
        &format!("/api/purchases/{}/corrections", entry["id"]),
        &json!({"reason":"Changed period","purchase":payment}),
    )
    .await;

    let draft = purchases(&app, &may).await;

    assert_eq!(draft["fields"], json!([]));
    assert_eq!(draft["review"][0]["issue"], json!({"already_claimed":"2025-04-01"}));
    assert_ne!(draft["review"][0]["entry_id"], entry["id"]);

    app.create(
        &format!("{may}/filing"),
        &json!({"filing_date":"2025-06-20","amount":"0","figures":[]}),
    )
    .await;

    assert_eq!(app.get(&may).await.1["filed"]["purchases"], json!([]));
    assert_eq!(
        app.get(&april).await.1["filed"]["purchases"][0]["payment"],
        entry["payment"]
    );
}

#[sqlx::test(migrator = "acebau_database::MIGRATOR")]
async fn ca3_omission_deadline_runs_from_original_eligibility(pool: PgPool) {
    let app = business(pool, "2024-01-01").await;
    let original = declaration(&app, "2024-12-01").await;
    let april = declaration(&app, "2025-04-01").await;
    let mut payment = purchase("A");

    app.create(
        &format!("{original}/filing"),
        &json!({"filing_date":"2025-01-20","amount":"0","figures":[]}),
    )
    .await;

    payment["original_month"] = json!("2024-12-01");
    payment["catch_up_reason"] = json!("Invoice left out");

    documented(&app, &payment).await;

    payment["reference"] = json!("B");
    payment["issue_date"] = json!("2025-02-01");

    documented(&app, &payment).await;

    app.create(
        &format!("{april}/filing"),
        &json!({"filing_date":"2026-12-31","amount":"0","figures":[]}),
    )
    .await;

    let draft = purchases(&app, &april).await;

    assert_eq!(draft["review"][0]["issue"], "expired_omission");
    assert_eq!(draft["review"][1]["issue"], "unconfirmed_omission");
    assert_eq!(draft["fields"], json!([]));
}

#[sqlx::test(migrator = "acebau_database::MIGRATOR")]
async fn ca3_filed_support_without_a_deduction_allows_a_later_omission(pool: PgPool) {
    let app = business(pool, "2024-01-01").await;
    let april = declaration(&app, "2025-04-01").await;
    let may = declaration(&app, "2025-05-01").await;
    let payment = purchase("Late proof");
    let entry = app.create("/api/purchases", &payment).await;
    let uri = format!("/api/purchases/{}", entry["id"]);

    assert_eq!(purchases(&app, &april).await["review"][0]["issue"], "missing_evidence");

    app.create(
        &format!("{april}/filing"),
        &json!({"filing_date":"2025-05-20","amount":"0","figures":[]}),
    )
    .await;

    document_omission(&app, &uri, payment).await;
    app.create(
        &format!("{may}/filing"),
        &json!({"filing_date":"2025-06-20","amount":"-10","figures":[{"field":"21","amount":"10"}]}),
    )
    .await;

    let draft = purchases(&app, &may).await;

    assert_eq!(draft["review"], json!([]));
    assert_eq!(field(&draft, "21")["amount"], "10");
    assert_eq!(
        app.get(&april).await.1["filed"]["purchases"][0]["payment"],
        entry["payment"]
    );
}

#[sqlx::test(migrator = "acebau_database::MIGRATOR")]
async fn ca3_mid_month_liability_and_uncertain_allocations_need_evidence(pool: PgPool) {
    let app = business(pool, "2025-04-15").await;
    let april = declaration(&app, "2025-04-01").await;
    let may = declaration(&app, "2025-05-01").await;
    let mut payment = purchase("A");

    documented(&app, &payment).await;

    payment["reference"] = json!("B");
    payment["issue_date"] = json!("2025-04-15");
    payment["payment_date"] = json!("2025-04-19");

    let entry = documented(&app, &payment).await;
    let draft = purchases(&app, &april).await;

    assert_eq!(draft["review"][0]["issue"], "unconfirmed_liability");
    assert_eq!(field(&draft, "20")["amount"], "10");

    app.create(
        &format!("{april}/filing"),
        &json!({"filing_date":"2025-05-20","amount":"-5","figures":[{"field":"20","amount":"5"}]}),
    )
    .await;

    payment["deduction_month"] = json!("2025-05-01");
    payment["catch_up_reason"] = json!("Moved to May");

    app.create(
        &format!("/api/purchases/{}/corrections", entry["id"]),
        &json!({"reason":"Changed period","purchase":payment}),
    )
    .await;

    let draft = purchases(&app, &may).await;

    assert_eq!(draft["fields"], json!([]));
    assert_eq!(draft["review"][0]["issue"], json!({"uncertain_claim":"2025-04-01"}));
}

#[sqlx::test(migrator = "acebau_database::MIGRATOR")]
async fn ca3_pending_purchase_may_have_been_deducted_manually(pool: PgPool) {
    let app = business(pool, "2024-01-01").await;
    let april = declaration(&app, "2025-04-01").await;
    let may = declaration(&app, "2025-05-01").await;
    let mut pending = purchase("Pending");

    pending["vat_status"] = json!("pending");
    pending["retained_vat"] = json!("0");
    pending["vat_box"] = Value::Null;
    pending["deduction_month"] = Value::Null;

    let entry = app.create("/api/purchases", &pending).await;
    let uri = format!("/api/purchases/{}", entry["id"]);

    app.create(
        &format!("{april}/filing"),
        &json!({"filing_date":"2025-05-20","amount":"-10","figures":[{"field":"20","amount":"10"}]}),
    )
    .await;

    assert_eq!(app.get(&april).await.1["filed"]["purchases"], json!([]));

    document_omission(&app, &uri, purchase("Pending")).await;

    let draft = purchases(&app, &may).await;

    assert_eq!(draft["fields"], json!([]));
    assert_eq!(draft["review"][0]["issue"], json!({"uncertain_claim":"2025-04-01"}));
}

async fn check_manual_omission(pool: PgPool, filed_month: &str, filing_date: &str, draft_month: &str) {
    let app = business(pool, "2024-01-01").await;
    let april = declaration(&app, "2025-04-01").await;
    let filed = declaration(&app, filed_month).await;
    let draft = declaration(&app, draft_month).await;

    app.create(
        &format!("{april}/filing"),
        &json!({"filing_date":"2025-05-20","amount":"0","figures":[]}),
    )
    .await;
    app.create(
        &format!("{filed}/filing"),
        &json!({"filing_date":filing_date,"amount":"-10","figures":[{"field":"21","amount":"10"}]}),
    )
    .await;

    let mut payment = purchase("Late entry");

    payment["deduction_month"] = json!(draft_month);
    payment["catch_up_reason"] = json!("Invoice left out of April");

    documented(&app, &payment).await;

    let draft = purchases(&app, &draft).await;

    assert_eq!(draft["fields"], json!([]));
    assert_eq!(draft["review"][0]["issue"], json!({"uncertain_claim":filed_month}));
}

#[sqlx::test(migrator = "acebau_database::MIGRATOR")]
async fn ca3_manual_omission_can_precede_the_purchase_register_entry(pool: PgPool) {
    check_manual_omission(pool, "2025-05-01", "2025-06-20", "2025-06-01").await;
}

#[sqlx::test(migrator = "acebau_database::MIGRATOR")]
async fn ca3_manual_omission_also_blocks_an_earlier_draft(pool: PgPool) {
    check_manual_omission(pool, "2025-06-01", "2025-07-20", "2025-05-01").await;
}
