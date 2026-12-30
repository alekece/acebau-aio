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
async fn ca3_uses_only_the_collected_share_even_after_delivery(pool: PgPool) {
    let app = business(pool, "2025-03-01").await;
    let uri = invoice(&app, "G2", "2025-03-03", "20", "120").await;
    revise(&app, &uri, json!({"sale_date":"2025-03-03","supply":"goods"})).await;
    invoice(&app, "Unpaid", "2025-03-04", "20", "120").await;
    let march = sales(&app, "2025-03-01").await;
    assert_eq!(march["vat_due"], "0");
    assert_eq!(march["fields"], json!([]));
    assert_eq!(march["review"], json!([]));

    for date in ["2025-04-04", "2025-05-04"] {
        let payment = json!({"new":{"key":date,"receipt":receipt(date,"50","10","60")}});
        assert_eq!(
            app.json("POST", &format!("{uri}/payments"), &payment).await.0,
            StatusCode::OK
        );
    }
    assert_eq!(sales(&app, "2025-03-01").await, march);
    for (month, day) in [("2025-04-01", "2025-04-04"), ("2025-05-01", "2025-05-04")] {
        let draft = sales(&app, month).await;
        assert_eq!(field(&draft, "A1")["amount"], "50");
        assert_eq!(draft["vat_due"], "10");
        let lines = &field(&draft, "08")["activities"][0]["lines"];
        assert_eq!(lines.as_array().unwrap().len(), 1);
        assert_eq!(lines[0]["tax_date"], day);
        assert!(lines[0]["receipt_id"].is_number());
        let detail = app.get(&declaration(&app, month).await).await.1;
        assert_eq!(detail["current"]["receipts"].as_array().unwrap().len(), 1);
    }
}

#[sqlx::test(migrator = "acebau_database::MIGRATOR")]
async fn ca3_accepts_a_balance_without_delivery_facts_and_requires_a_document_to_file(pool: PgPool) {
    let app = business(pool, "2025-03-01").await;
    let uri = invoice(&app, "G1", "2025-03-03", "20", "120").await;
    let payment = json!({"balance":{
        "key":"G1-transfer", "collection_date":"2025-04-04", "payment_method":"Transfer", "gross":"120"
    }});
    let (status, body) = app.json("POST", &format!("{uri}/payments"), &payment).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let april = declaration(&app, "2025-04-01").await;
    let filing = json!({"filing_date":"2025-05-10","amount":"20","figures":[{"field":"08","amount":"100"}]});
    assert_eq!(
        app.json("POST", &format!("{april}/filing"), &filing).await.0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    assert_eq!(sales(&app, "2025-04-01").await["vat_due"], "20");
}

#[sqlx::test(migrator = "acebau_database::MIGRATOR")]
async fn ca3_counts_advances_and_final_payments_for_goods_and_services(pool: PgPool) {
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

    for (period, net, vat, count) in [("2025-04-01", "75", "15", 3), ("2025-06-01", "225", "45", 3)] {
        let draft = sales(&app, period).await;
        let standard = field(&draft, "08");
        let lines = standard["activities"][0]["lines"].as_array().unwrap();

        assert_eq!(draft["review"], json!([]));
        assert_eq!(draft["vat_due"], vat);
        assert_eq!(standard["amount"], net);
        assert_eq!(lines.len(), count);
        assert!(lines.iter().all(|l| l["receipt_id"].is_number()));
    }
    assert_eq!(sales(&app, "2025-05-01").await["fields"], json!([]));
}

#[sqlx::test(migrator = "acebau_database::MIGRATOR")]
async fn ca3_places_documented_cross_border_sales_in_the_collection_month(pool: PgPool) {
    let app = business(pool, "2025-03-01").await;
    let uri = invoice(&app, "A", "2025-04-29", "0", "100").await;
    revise(
        &app,
        &uri,
        json!({"sale_date":"2025-04-28","supply":"goods","zero_vat_reason":"intra_community_supply",
        "evidence":"Dispatch R2 to Belgium, buyer VAT ID checked, statement filed"}),
    )
    .await;
    let payment = json!({"balance":{"key":"A-transfer","collection_date":"2025-05-01","payment_method":"Transfer","gross":"100"}});
    assert_eq!(
        app.json("POST", &format!("{uri}/payments"), &payment).await.0,
        StatusCode::OK
    );
    let created = app
        .create("/api/receipts", &receipt("2025-05-03", "60", "0", "60"))
        .await;
    let uri = format!("/api/receipts/{}", created["id"]);
    revise(&app, &uri, json!({"sale_date":"2025-04-29","supply":"services"})).await;
    assert_eq!(sales(&app, "2025-04-01").await["fields"], json!([]));
    assert_eq!(
        sales(&app, "2025-05-01").await["review"][0]["issue"],
        json!({"facts":"missing_reason"})
    );
    revise(&app, &uri, json!({"zero_vat_reason":"service_outside_france"})).await;
    assert_eq!(
        sales(&app, "2025-05-01").await["review"][0]["issue"],
        json!({"facts":"missing_evidence"})
    );
    revise(
        &app,
        &uri,
        json!({"evidence":"B2B contract R4 establishes service taxable in Belgium"}),
    )
    .await;
    let may = sales(&app, "2025-05-01").await;
    assert_eq!(may["review"], json!([]));
    assert_eq!(may["vat_due"], "0");
    assert_eq!(field(&may, "E2")["amount"], "60");
    assert_eq!(field(&may, "F2")["amount"], "100");
    assert_eq!(field(&may, "F2")["activities"][0]["lines"][0]["tax_date"], "2025-05-01");
}

#[sqlx::test(migrator = "acebau_database::MIGRATOR")]
async fn ca3_reviews_undated_intra_community_sales_on_collection(pool: PgPool) {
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

    let draft = sales(&app, "2025-04-01").await;
    assert_eq!(draft["fields"], json!([]));
    assert_eq!(draft["review"][0]["issue"], "missing_invoice_date");
    assert_eq!(draft["review"][0]["source"]["receipt_id"], created["id"]);

    entry["issue_date"] = json!("2025-04-20");
    app.create(
        &format!("{uri}/corrections"),
        &json!({"receipt":entry,"reason":"Found advance invoice"}),
    )
    .await;

    assert_eq!(
        sales(&app, "2025-04-01").await["review"][0]["issue"],
        "missing_invoice_date"
    );

    entry["issue_date"] = json!("2025-05-02");
    app.create(
        &format!("{uri}/corrections"),
        &json!({"receipt":entry,"reason":"Confirmed invoice date"}),
    )
    .await;

    let april = sales(&app, "2025-04-01").await;
    let may = sales(&app, "2025-05-01").await;

    assert_eq!(april["review"], json!([]));
    assert_eq!(field(&april, "F2")["amount"], "100");
    assert_eq!(may["review"], json!([]));
    assert_eq!(may["fields"], json!([]));
}

#[sqlx::test(migrator = "acebau_database::MIGRATOR")]
async fn ca3_does_not_repeat_an_earlier_collection_covered_by_a_filed_f2_balance(pool: PgPool) {
    let app = business(pool.clone(), "2025-03-01").await;
    let mut entry = receipt("2025-04-28", "100", "0", "100");
    entry["issue_date"] = json!("2025-05-02");
    let created = app.create("/api/receipts", &entry).await;
    let uri = format!("/api/receipts/{}", created["id"]);
    revise(
        &app,
        &uri,
        json!({"sale_date":"2025-04-28","supply":"goods","zero_vat_reason":"intra_community_supply",
            "evidence":"Dispatch R2 to Belgium, buyer VAT ID checked, statement filed"}),
    )
    .await;
    assert_eq!(field(&sales(&app, "2025-04-01").await, "F2")["amount"], "100");
    let may = declaration(&app, "2025-05-01").await;

    // Legacy F2 included the full sale even when the receipt preceded the invoice.
    sqlx::query(
        "UPDATE monthly_returns SET filing_date = '2025-06-04', amount = 0,
             figures = ARRAY[ROW('F2',100)::declared_figure], receipt_entries = '{}', purchase_entries = '{}',
             ca3 = ROW('2025-05-01',false,ARRAY[
                 ROW('F2','100','0',ARRAY[
                     ROW('Design','100','0',ARRAY[
                         ROW(ROW(NULL,1)::sale_source,NULL,'2025-05-02','100','0')::ca3_line
                     ])::ca3_activity
                 ])::ca3_sales_field
             ],'{}',ARRAY[ROW(ROW(NULL,1)::sale_source,
                     ROW('2025-04-28','goods',NULL,NULL,'intra_community_supply','Dispatch R2')::ca3_sale_facts,NULL,
                     ARRAY(SELECT entry_id FROM receipts),NULL)::ca3_sale_input
             ],'{}','{}',NULL,ROW('0','0',0,'0')::ca3_estimate,'{}')::ca3_calculation
         WHERE authority = 'tva' AND period = '2025-05-01'",
    )
    .execute(&pool)
    .await
    .unwrap();
    let april = sales(&app, "2025-04-01").await;
    assert_eq!(april["fields"], json!([]));
    assert_eq!(april["review"][0]["issue"], "prior_filing");
    assert_eq!(field(&ca3(&app, &may).await["filed"], "F2")["amount"], "100");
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

    app.file_return(
        &uri,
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
async fn ca3_reviews_paid_credits_and_unconfirmed_rates_and_ignores_legacy_dates(pool: PgPool) {
    let app = business(pool, "2025-04-15").await;
    let goods = json!({"sale_date":"2025-04-15","supply":"goods"});
    let uri = invoice(&app, "R1", "2025-04-15", "20", "120").await;

    revise(&app, &uri, goods.clone()).await;

    let payment = json!({"new":{"key":"part","receipt":receipt("2025-04-15","50","10","60")}});
    assert_eq!(
        app.json("POST", &format!("{uri}/payments"), &payment).await.0,
        StatusCode::OK
    );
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

    let uri = format!("/api/invoices/{}/payments", created["id"]);
    assert_eq!(
        app.json(
            "POST",
            &uri,
            &json!({"new":{"key":"mixed","receipt":receipt("2025-04-16","100","20","120")}})
        )
        .await
        .0,
        StatusCode::OK
    );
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

    assert_eq!(field(&april, "A1")["amount"], "45");
    assert_eq!(issues.len(), 4);
    assert_eq!(issues.iter().filter(|issue| *issue == "unconfirmed_rate").count(), 2);
    assert!(issues.contains(&json!("credit_note")));
    assert!(issues.contains(&json!("before_liability")));
    let may = sales(&app, "2025-05-01").await;
    assert_eq!(may["review"], json!([]));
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
async fn ca3_does_not_move_an_unsupported_advance_to_the_delivery_month(pool: PgPool) {
    let app = business(pool, "2022-01-01").await;
    let uri = invoice(&app, "G2", "2024-01-02", "20", "120").await;
    let advance = json!({"new":{"key":"deposit","receipt":receipt("2022-12-30","25","5","30")}});

    revise(&app, &uri, json!({"sale_date":"2024-01-02","supply":"goods"})).await;
    assert_eq!(
        app.json("POST", &format!("{uri}/payments"), &advance).await.0,
        StatusCode::OK
    );

    let january = sales(&app, "2024-01-01").await;

    assert_eq!(january["fields"], json!([]));
    assert_eq!(january["vat_due"], "0");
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
        equipment["professional_share"] = json!("0.50");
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
    assert_eq!(equipment["activities"][1]["lines"][0]["professional_share"], "0.50");

    let supplies = field(&draft, "20");
    let line = &supplies["activities"][0]["lines"][0];

    assert_eq!(supplies["amount"], "10");
    assert_eq!(line["purchase_id"], ordinary["id"]);
    assert_eq!(line["original_month"], "2025-04-01");
    assert_eq!(line["payment_date"], "2024-12-18");
    assert!(line["evidence_id"].is_number());

    let february = declaration(&app, "2025-02-01").await;

    app.file_return(
        &february,
        &json!({"filing_date":"2025-03-20","amount":"0","figures":[]}),
    )
    .await;
    app.file_return(
        &april,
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

    app.file_return(
        &april,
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

    app.file_return(&may, &json!({"filing_date":"2025-06-20","amount":"0","figures":[]}))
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

    app.file_return(
        &original,
        &json!({"filing_date":"2025-01-20","amount":"0","figures":[]}),
    )
    .await;

    payment["original_month"] = json!("2024-12-01");
    payment["catch_up_reason"] = json!("Invoice left out");

    documented(&app, &payment).await;

    payment["reference"] = json!("B");
    payment["issue_date"] = json!("2025-02-01");

    documented(&app, &payment).await;

    app.file_return(&april, &json!({"filing_date":"2026-12-31","amount":"0","figures":[]}))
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

    app.file_return(&april, &json!({"filing_date":"2025-05-20","amount":"0","figures":[]}))
        .await;

    document_omission(&app, &uri, payment).await;
    app.file_return(
        &may,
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
async fn ca3_purchase_dates_are_checked_independently_of_payment(pool: PgPool) {
    let app = business(pool, "2025-04-15").await;
    let april = declaration(&app, "2025-04-01").await;
    let mut payment = purchase("Undated");
    payment["issue_date"] = Value::Null;
    payment["payment_date"] = json!("2025-04-19");
    let entry = documented(&app, &payment).await;
    let uri = format!("/api/purchases/{}/corrections", entry["id"]);

    let draft = purchases(&app, &april).await;
    assert_eq!(draft["review"][0]["issue"], "missing_invoice_date");
    assert_eq!(draft["fields"], json!([]));

    payment["issue_date"] = json!("2025-04-10");
    app.create(&uri, &json!({"reason":"Invoice date","purchase":payment}))
        .await;
    let early = purchases(&app, &april).await;
    assert_eq!(early["review"][0]["issue"], "unconfirmed_liability");
    assert_eq!(early["fields"], json!([]));

    payment["issue_date"] = json!("2025-04-15");
    app.create(&uri, &json!({"reason":"Corrected date","purchase":payment}))
        .await;
    let eligible = purchases(&app, &april).await;
    assert_eq!(eligible["review"], json!([]));
    assert_eq!(field(&eligible, "20")["amount"], "10");
}

#[sqlx::test(migrator = "acebau_database::MIGRATOR")]
async fn ca3_rechecks_liability_when_the_invoice_date_or_settings_change(pool: PgPool) {
    let app = business(pool, "2025-04-15").await;
    let may = declaration(&app, "2025-05-01").await;
    let entry = documented(
        &app,
        &json!({
            "supplier":"Mica","payment_date":"2025-05-04","payment_method":"Card",
            "net":"80","vat":"16","other_taxes":"0","gross":"96","professional_share":"1",
            "vat_status":"retained","retained_vat":"16","vat_box":"20"
        }),
    )
    .await;
    let uri = format!("/api/purchases/{}/corrections", entry["id"]);
    let mut payment = entry["payment"].clone();
    assert_eq!(payment["original_month"], "2025-05-01");
    assert_eq!(field(&purchases(&app, &may).await, "20")["amount"], "16");

    payment["issue_date"] = json!("2025-04-10");
    let updated = app
        .create(&uri, &json!({"reason":"Invoice received","purchase":payment}))
        .await;
    assert_eq!(updated["review_status"], "pending");
    assert_eq!(updated["proposed_vat"], "0");
    assert_eq!(updated["payment"]["retained_vat"], "16");
    let pending = app.get("/api/purchases?vat_status=pending").await.1;
    assert_eq!(pending["page"]["total"], 1);
    assert_eq!(pending["totals"]["retained_vat"], "0");
    let excluded = purchases(&app, &may).await;
    assert_eq!(excluded["fields"], json!([]));
    assert_eq!(excluded["review"][0]["issue"], "unconfirmed_liability");
    assert_eq!(excluded["deductible_vat"], "0");

    app.set_business_dates(json!({"vat_liability":{"from":"2025-04-10"}}))
        .await;
    let retained = app.get("/api/purchases?vat_status=retained").await.1;
    assert_eq!(retained["page"]["total"], 1);
    assert_eq!(retained["totals"]["retained_vat"], "16");
    assert_eq!(field(&purchases(&app, &may).await, "20")["amount"], "16");
    app.set_business_dates(json!({"vat_liability":{"from":"2025-04-11"}}))
        .await;
    assert_eq!(purchases(&app, &may).await["deductible_vat"], "0");

    payment["issue_date"] = json!("2025-05-04");
    payment["payment_date"] = json!("2025-04-10");
    app.create(&uri, &json!({"reason":"Payment date","purchase":payment}))
        .await;
    assert_eq!(purchases(&app, &may).await["deductible_vat"], "0");
}

#[sqlx::test(migrator = "acebau_database::MIGRATOR")]
async fn ca3_deferred_purchase_needs_the_date_of_the_invoice_for_the_omission(pool: PgPool) {
    let app = business(pool, "2024-01-01").await;
    let april = declaration(&app, "2025-04-01").await;
    let may = declaration(&app, "2025-05-01").await;
    let mut payment = purchase("Undated");
    payment["issue_date"] = Value::Null;
    payment["payment_date"] = json!("2025-04-19");
    let entry = documented(&app, &payment).await;
    let uri = format!("/api/purchases/{}", entry["id"]);

    assert_eq!(
        app.json(
            "PATCH",
            &format!("{april}/purchases"),
            &json!({"exclude":[entry["id"]]})
        )
        .await
        .0,
        StatusCode::NO_CONTENT
    );
    file(&app, &april, "2025-05-10", "0", json!([])).await;
    let draft = purchases(&app, &may).await;
    assert_eq!(draft["review"][0]["issue"], "missing_invoice_date");
    assert_eq!(draft["fields"], json!([]));

    let mut deferred = app.get(&uri).await.1["payment"].clone();
    deferred["issue_date"] = json!("2025-04-11");
    app.create(
        &format!("{uri}/corrections"),
        &json!({"reason":"Invoice date","purchase":deferred}),
    )
    .await;
    assert_eq!(field(&purchases(&app, &may).await, "21")["amount"], "10");
    assert_eq!(ca3(&app, &april).await["sources_changed"], false);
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

    app.file_return(
        &april,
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

    app.file_return(
        &april,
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

    app.file_return(&april, &json!({"filing_date":"2025-05-20","amount":"0","figures":[]}))
        .await;
    app.file_return(
        &filed,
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

async fn ca3(app: &TestApp, uri: &str) -> Value {
    let (status, body) = app.get(&format!("{uri}/ca3")).await;

    assert_eq!(status, StatusCode::OK, "{body}");

    body
}

async fn file(app: &TestApp, uri: &str, date: &str, amount: &str, figures: Value) {
    let body = json!({"filing_date":date, "amount":amount, "figures":figures});
    app.attach_filing_receipt(uri).await;
    let (status, response) = app.json("POST", &format!("{uri}/filing"), &body).await;

    assert_eq!(status, StatusCode::CREATED, "{response}");
}

#[sqlx::test(migrator = "acebau_database::MIGRATOR")]
async fn ca3_keeps_the_invoice_original_even_after_replacement_and_cancellation(pool: PgPool) {
    let app = business(pool, "2025-03-01").await;
    let uri = invoice(&app, "G3", "2025-03-03", "20", "120").await;
    revise(&app, &uri, json!({"sale_date":"2025-03-03","supply":"goods"})).await;
    let payment =
        json!({"balance":{"key":"transfer","collection_date":"2025-03-10","payment_method":"Transfer","gross":"120"}});
    assert_eq!(
        app.json("POST", &format!("{uri}/payments"), &payment).await.0,
        StatusCode::OK
    );
    let originals = format!("{uri}/originals");
    let (status, proof) = app.upload("POST", &originals, "original.pdf", b"%PDF-1.7 A").await;
    assert_eq!(status, StatusCode::CREATED);

    let march = declaration(&app, "2025-03-01").await;
    file(&app, &march, "2025-04-15", "20", json!([{"field":"08","amount":"100"}])).await;
    let (status, replacement) = app.upload("POST", &originals, "replacement.pdf", b"%PDF-1.7 B").await;
    assert_eq!(status, StatusCode::CREATED);
    let updated = ca3(&app, &march).await;
    assert_eq!(
        updated["current"]["sale_inputs"][0]["invoice"]["original_id"],
        replacement["id"]
    );
    assert_eq!(
        updated["filed"]["sale_inputs"][0]["invoice"],
        json!({
            "reference":"G3", "customer":"Lodge", "net":"100","vat":"20","original_id":proof["id"]
        })
    );
    assert_eq!(app.delete(&uri).await.0, StatusCode::NO_CONTENT);
    let cancelled = ca3(&app, &march).await;
    assert_eq!(cancelled["current"]["sale_inputs"], json!([]));
    assert_eq!(cancelled["filed"], updated["filed"]);
}

#[sqlx::test(migrator = "acebau_database::MIGRATOR")]
async fn ca3_applies_only_the_carried_credit_and_keeps_the_filed_inputs(pool: PgPool) {
    let app = business(pool, "2025-03-01").await;
    let march = declaration(&app, "2025-03-01").await;
    let april = declaration(&app, "2025-04-01").await;

    file(
        &app,
        &march,
        "2025-04-18",
        "-800",
        json!([
            {"field":"26","amount":"785"},{"field":"27","amount":"15"}
        ]),
    )
    .await;

    let entry = app
        .create("/api/receipts", &receipt("2025-04-18", "200", "40", "240"))
        .await;

    let source = format!("/api/receipts/{}", entry["id"]);

    revise(&app, &source, json!({"sale_date":"2025-04-16","supply":"goods"})).await;
    let mut supplies = purchase("P1");
    supplies["issue_date"] = json!("2025-04-15");
    supplies["payment_date"] = json!("2025-04-16");
    documented(&app, &supplies).await;

    let draft = ca3(&app, &april).await;

    assert_eq!(draft, ca3(&app, &april).await);

    let proposal = &draft["current"];

    assert_eq!(proposal["fields"].as_array().unwrap().len(), 4);
    assert_eq!(field(proposal, "A1")["unit"], "HT");
    assert_eq!(field(proposal, "08")["vat"], "40");
    assert_eq!(field(proposal, "20")["unit"], "VAT");
    assert_eq!(field(proposal, "20")["activities"][0]["lines"][0]["purchase_id"], 1);
    assert_eq!(field(proposal, "22")["amount"], "15");
    assert_eq!(field(proposal, "22")["declaration_id"], proposal["previous"]["id"]);
    assert_eq!(proposal["previous"]["refund"], "785");
    assert_eq!(
        proposal["estimate"],
        json!({"vat_due":"40","deductible_vat":"10","available_credit":"15","balance":"15"})
    );

    let submitted = json!([{"field":"08","amount":"205"},{"field":"20","amount":"10"},{"field":"22","amount":"15"}]);

    file(&app, &april, "2025-05-15", "16", submitted.clone()).await;

    let (status, _) = app
        .json("POST", &format!("{march}/settlement"), &json!({"credit":"2025-05-20"}))
        .await;

    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(ca3(&app, &april).await["sources_changed"], false);
    revise(&app, &source, json!({"sale_date":"2025-04-15"})).await;
    assert_eq!(ca3(&app, &april).await["sources_changed"], true);
    app.set_business_dates(json!({"business_start":"2022-01-01","vat_liability":{"from":"2025-04-17"}}))
        .await;

    let reopened = ca3(&app, &april).await;

    assert_eq!(reopened["filed"], *proposal);
    assert_eq!(reopened["declaration"]["figures"], submitted);
    assert_eq!(reopened["declaration"]["status"], "payment_due");
    assert_eq!(reopened["current"]["estimate"]["vat_due"], "0");
    assert_eq!(reopened["current"]["estimate"]["deductible_vat"], "0");
    assert_eq!(reopened["filed"]["estimate"]["deductible_vat"], "10");
    assert_eq!(reopened["current"]["vat_liability"]["from"], "2025-04-17");

    let may = ca3(&app, &declaration(&app, "2025-05-01").await).await;

    assert_eq!(may["current"]["estimate"]["available_credit"], "0");
    assert_eq!(may["current"]["fields"], json!([]));
}

#[sqlx::test(migrator = "acebau_database::MIGRATOR")]
async fn ca3_credit_stops_at_the_next_return_unless_carried_again(pool: PgPool) {
    let app = business(pool, "2024-12-01").await;
    let december = declaration(&app, "2024-12-01").await;
    let january = declaration(&app, "2025-01-01").await;
    let february = declaration(&app, "2025-02-01").await;

    assert_eq!(ca3(&app, &december).await["current"]["estimate"]["balance"], "0");

    let missing = ca3(&app, &january).await;

    assert_eq!(missing["current"]["warnings"], json!(["missing_previous_return"]));
    assert_eq!(missing["current"]["estimate"]["balance"], Value::Null);
    file(
        &app,
        &december,
        "2025-01-10",
        "-800",
        json!([{"field":"27","amount":"800"}]),
    )
    .await;

    let draft = ca3(&app, &january).await;

    assert_eq!(draft["current"]["estimate"]["balance"], "-800");
    assert_eq!(draft["current"]["previous"]["period"], "2024-12-01");
    assert_eq!(
        ca3(&app, &february).await["current"]["estimate"]["balance"],
        Value::Null
    );
    file(
        &app,
        &january,
        "2025-02-10",
        "-800",
        json!([{"field":"22","amount":"800"},{"field":"26","amount":"800"}]),
    )
    .await;

    let filed = ca3(&app, &january).await;

    assert_eq!(filed["declaration"]["status"], "credit_pending");
    assert_eq!(filed["filing_warnings"], json!([]));
    assert_eq!(ca3(&app, &february).await["current"]["estimate"]["balance"], "0");

    file(
        &app,
        &february,
        "2025-03-10",
        "-10",
        json!([{"field":"22","amount":"800"},{"field":"27","amount":"6"}]),
    )
    .await;

    assert_eq!(
        ca3(&app, &february).await["filing_warnings"],
        json!(["uncertain_allocation", "unconfirmed_credit_use"])
    );

    let march = ca3(&app, &declaration(&app, "2025-03-01").await).await;

    assert_eq!(march["current"]["warnings"], json!(["uncertain_allocation"]));
    assert_eq!(march["current"]["estimate"]["available_credit"], Value::Null);
    assert_eq!(march["current"]["fields"], json!([]));
}

#[sqlx::test(migrator = "acebau_database::MIGRATOR")]
async fn ca3_never_reconstructs_a_legacy_filing_or_carries_uncertain_credit(pool: PgPool) {
    sqlx::query(
        "INSERT INTO monthly_returns
        (authority, period, filing_date, amount, figures, receipt_entries, purchase_entries, credit_date)
        VALUES ('tva','2025-02-01','2025-03-10',-10,'{}','{}','{}',NULL),
               ('tva','2025-03-01','2025-04-10',-10,ARRAY[ROW('27',10)::declared_figure],'{}','{}','2025-04-22')",
    )
    .execute(&pool)
    .await
    .unwrap();

    let app = business(pool, "2025-02-01").await;
    let march = ca3(&app, &declaration(&app, "2025-03-01").await).await;

    assert_eq!(march["declaration"]["amount"], "-10");
    assert_eq!(march["declaration"]["figures"][0]["field"], "27");
    assert_eq!(march["filed"], Value::Null);
    assert_eq!(march["sources_changed"], Value::Null);
    assert_eq!(
        march["filing_warnings"],
        json!(["uncertain_allocation", "missing_calculation"])
    );
    assert_eq!(march["current"]["warnings"], json!(["uncertain_allocation"]));

    let april = ca3(&app, &declaration(&app, "2025-04-01").await).await;

    assert_eq!(april["current"]["warnings"], json!(["uncertain_allocation"]));
    assert_eq!(april["current"]["estimate"]["balance"], Value::Null);
}

#[sqlx::test(migrator = "acebau_database::MIGRATOR")]
async fn ca3_keeps_incomplete_amounts_out_of_the_balance(pool: PgPool) {
    let app = business(pool, "2023-12-01").await;
    let unsupported = ca3(&app, &declaration(&app, "2023-12-01").await).await;

    assert_eq!(unsupported["current"]["warnings"], json!(["unsupported_period"]));
    assert_eq!(unsupported["current"]["fields"], json!([]));
    assert_eq!(unsupported["current"]["estimate"]["balance"], Value::Null);

    app.set_business_dates(json!({"business_start":"2022-01-01","vat_liability":{"from":"2025-04-01"}}))
        .await;
    app.create("/api/receipts", &receipt("2025-04-10", "50", "0", "50"))
        .await;
    let mut supplies = purchase("P2");
    supplies["issue_date"] = json!("2025-04-10");
    supplies["payment_date"] = json!("2025-04-12");
    app.create("/api/purchases", &supplies).await;

    let april = declaration(&app, "2025-04-01").await;
    let draft = ca3(&app, &april).await;

    assert_eq!(
        draft["current"]["warnings"],
        json!(["unresolved_sales", "unresolved_purchases"])
    );
    assert_eq!(draft["sales_review"][0]["source"]["receipt_id"], 1);
    assert_eq!(draft["purchases_review"][0]["issue"], "missing_evidence");
    assert_eq!(draft["current"]["estimate"]["balance"], Value::Null);
    file(&app, &april, "2025-05-10", "0", json!([])).await;
    assert_eq!(ca3(&app, &april).await["filed"], draft["current"]);

    let rows = app.get("/api/declarations").await.1;

    let urssaf = rows
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["authority"] == "urssaf")
        .unwrap();

    assert_eq!(
        app.get(&format!("/api/declarations/{}/ca3", urssaf["id"])).await.0,
        StatusCode::NOT_FOUND
    );
}

#[sqlx::test(migrator = "acebau_database::MIGRATOR")]
async fn ca3_moved_start_does_not_discard_previous_credit(pool: PgPool) {
    let app = business(pool, "2025-03-01").await;
    let march = declaration(&app, "2025-03-01").await;
    let april = declaration(&app, "2025-04-01").await;

    file(&app, &march, "2025-04-18", "-15", json!([{"field":"27","amount":"15"}])).await;
    app.set_business_dates(json!({"business_start":"2022-01-01","vat_liability":{"from":"2025-04-01"}}))
        .await;

    let draft = ca3(&app, &april).await;

    assert_eq!(draft["current"]["previous"]["carried"], "15");
    assert_eq!(draft["current"]["warnings"], json!(["uncertain_allocation"]));
    assert_eq!(draft["current"]["estimate"]["available_credit"], Value::Null);
    assert_eq!(draft["current"]["estimate"]["balance"], Value::Null);

    file(&app, &april, "2025-05-18", "-15", json!([])).await;
    app.set_business_dates(json!({"business_start":"2022-01-01","vat_liability":{"from":"2025-05-01"}}))
        .await;

    let may = declaration(&app, "2025-05-01").await;
    let uncertain = ca3(&app, &may).await;

    assert_eq!(uncertain["current"]["warnings"], json!(["uncertain_allocation"]));
    assert_eq!(uncertain["current"]["estimate"]["balance"], Value::Null);

    file(&app, &may, "2025-06-18", "-15", json!([{"field":"26","amount":"15"}])).await;
    app.set_business_dates(json!({"business_start":"2022-01-01","vat_liability":{"from":"2025-06-01"}}))
        .await;

    let june = ca3(&app, &declaration(&app, "2025-06-01").await).await;
    assert_eq!(june["current"]["estimate"]["available_credit"], "0");
}

#[sqlx::test(migrator = "acebau_database::MIGRATOR")]
async fn ca3_detects_corrections_to_an_unresolved_sale(pool: PgPool) {
    let app = business(pool, "2025-04-01").await;
    let entry = app
        .create("/api/receipts", &receipt("2025-04-18", "100", "0", "100"))
        .await;
    let source = format!("/api/receipts/{}", entry["id"]);
    let april = declaration(&app, "2025-04-01").await;

    revise(&app, &source, json!({"sale_date":"2025-04-16","supply":"goods"})).await;

    let draft = ca3(&app, &april).await;

    assert_eq!(draft["sales_review"][0]["issue"], json!({"facts":"missing_reason"}));
    file(&app, &april, "2025-05-15", "0", json!([])).await;

    assert_eq!(
        draft["current"]["sale_inputs"][0]["issue"],
        json!({"kind":"facts","review":"missing_reason"})
    );

    let same_values = json!({"receipt":receipt("2025-04-18", "100", "0", "100"),"reason":"Checked receipt"});

    assert_eq!(
        app.json("POST", &format!("{source}/corrections"), &same_values).await.0,
        StatusCode::CREATED
    );
    let revised = ca3(&app, &april).await;

    assert_eq!(revised["sales_review"][0]["issue"], json!({"facts":"missing_reason"}));
    assert_eq!(revised["sources_changed"], true);
    assert_ne!(
        revised["current"]["sale_inputs"][0]["receipt_entries"],
        draft["current"]["sale_inputs"][0]["receipt_entries"]
    );

    let correction = json!({"receipt":receipt("2025-04-18", "100", "10", "110"),"reason":"VAT correction"});

    assert_eq!(
        app.json("POST", &format!("{source}/corrections"), &correction).await.0,
        StatusCode::CREATED
    );
    let corrected = ca3(&app, &april).await;

    assert_eq!(corrected["sales_review"][0]["issue"], "unconfirmed_rate");
    assert_eq!(corrected["sources_changed"], true);
    assert_eq!(corrected["filed"], draft["current"]);
}

#[sqlx::test(migrator = "acebau_database::MIGRATOR")]
async fn ca3_exclusions_recalculate_only_the_draft_and_freeze_at_filing(pool: PgPool) {
    let app = business(pool, "2025-03-01").await;
    let march = declaration(&app, "2025-03-01").await;
    let april = declaration(&app, "2025-04-01").await;

    file(&app, &march, "2025-04-10", "-40", json!([{"field":"27","amount":"40"}])).await;

    let entry = app
        .create("/api/receipts", &receipt("2025-04-18", "4650", "930", "5580"))
        .await;
    revise(
        &app,
        &format!("/api/receipts/{}", entry["id"]),
        json!({"sale_date":"2025-04-16","supply":"goods"}),
    )
    .await;

    let mut large = purchase("P1");
    large["net"] = json!("460");
    large["vat"] = json!("92");
    large["gross"] = json!("552");
    large["retained_vat"] = json!("92");
    large["issue_date"] = json!("2025-04-12");
    large["payment_date"] = json!("2025-04-12");
    let retained = documented(&app, &large).await;

    let mut small = purchase("P2");
    small["retained_vat"] = json!("8");
    small["original_month"] = json!("2025-03-01");
    small["issue_date"] = json!("2025-03-14");
    small["payment_date"] = json!("2025-03-14");
    small["catch_up_reason"] = json!("Late evidence");
    let omitted = documented(&app, &small).await;
    let id = &omitted["id"];
    let draft = ca3(&app, &april).await;

    assert_eq!(draft["current"]["estimate"]["balance"], "790", "{draft}");
    let target = format!("{april}/purchases");
    let exclude = json!({"exclude":[id]});
    let restore = json!({"restore":[id]});

    for invalid in [json!({"exclude":[]}), json!({"exclude":[id,999]}), restore.clone()] {
        assert_eq!(
            app.json("PATCH", &target, &invalid).await.0,
            StatusCode::UNPROCESSABLE_ENTITY
        );
    }

    assert_eq!(app.json("PATCH", &target, &exclude).await.0, StatusCode::NO_CONTENT);
    let revised = ca3(&app, &april).await;
    assert_eq!(revised["declaration"]["excluded_purchases"], json!([id]));
    assert_eq!(revised["current"]["estimate"]["balance"], "798");
    assert_eq!(purchases(&app, &april).await["deductible_vat"], "92");
    assert_eq!(app.json("PATCH", &target, &restore).await.0, StatusCode::NO_CONTENT);
    assert_eq!(ca3(&app, &april).await, draft);

    assert_eq!(app.json("PATCH", &target, &exclude).await.0, StatusCode::NO_CONTENT);
    file(
        &app,
        &april,
        "2025-05-10",
        "798",
        json!([{"field":"20","amount":"92"},{"field":"22","amount":"40"}]),
    )
    .await;
    assert_eq!(
        app.json("PATCH", &target, &restore).await.0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    let filed = ca3(&app, &april).await;
    assert_eq!(filed["filed"], revised["current"]);
    assert_eq!(
        app.get(&format!("/api/purchases/{id}")).await.1["claimed_month"],
        Value::Null
    );
    assert_eq!(
        app.get(&format!("/api/purchases/{}", retained["id"])).await.1["claimed_month"],
        "2025-04-01"
    );

    let may = declaration(&app, "2025-05-01").await;
    let proposal = purchases(&app, &may).await;
    assert_eq!(proposal["deductible_vat"], "8");
    assert_eq!(field(&proposal, "21")["activities"][0]["lines"][0]["purchase_id"], *id);
    file(&app, &may, "2025-06-10", "-8", json!([{"field":"21","amount":"8"}])).await;
    let purchase = app.get(&format!("/api/purchases/{id}")).await.1;

    assert_eq!(purchase["claimed_month"], "2025-05-01");
    assert_eq!(purchase["payment"]["payment_date"], "2025-03-14");
    assert_eq!(purchase["payment"]["original_month"], "2025-03-01");
    assert_eq!(purchase["payment"]["deduction_month"], "2025-05-01");
    assert_eq!(ca3(&app, &april).await["filed"], filed["filed"]);
    assert_eq!(
        app.get(&april).await.1["filed"]["purchases"][1]["payment"],
        omitted["payment"]
    );
    assert_eq!(
        purchases(&app, &declaration(&app, "2025-06-01").await).await["fields"],
        json!([])
    );
}

#[sqlx::test(migrator = "acebau_database::MIGRATOR")]
async fn ca3_does_not_repeat_a_filed_balance_and_flags_uncertain_figures(pool: PgPool) {
    let app = business(pool.clone(), "2025-01-01").await;
    let uri = invoice(&app, "G4", "2025-01-03", "20", "120").await;
    let advance = json!({"new":{"key":"deposit","receipt":receipt("2025-02-20","25","5","30")}});
    assert_eq!(
        app.json("POST", &format!("{uri}/payments"), &advance).await.0,
        StatusCode::OK
    );
    let february = declaration(&app, "2025-02-01").await;
    file(
        &app,
        &february,
        "2025-03-03",
        "5",
        json!([{"field":"08","amount":"25"}]),
    )
    .await;
    let march = declaration(&app, "2025-03-01").await;

    // Earlier versions stored a delivery balance with no receipt identity.
    sqlx::query(
        "UPDATE monthly_returns SET filing_date = '2025-04-04', amount = 15,
             figures = ARRAY[ROW('08',75)::declared_figure], receipt_entries = '{}', purchase_entries = '{}',
             ca3 = ROW('2025-03-01',false,ARRAY[
                 ROW('08','75','15',ARRAY[
                     ROW('Design','75','15',ARRAY[
                         ROW(ROW(1,NULL)::sale_source,NULL,'2025-03-05','75','15')::ca3_line
                     ])::ca3_activity
                 ])::ca3_sales_field
             ],'{}',ARRAY[ROW(ROW(1,NULL)::sale_source,
                     ROW('2025-03-05','goods',NULL,NULL,NULL,NULL)::ca3_sale_facts,NULL,
                     ARRAY(SELECT entry_id FROM receipts),NULL)::ca3_sale_input
             ],'{}','{}',NULL,ROW('15','0',0,'15')::ca3_estimate,'{}')::ca3_calculation
         WHERE authority = 'tva' AND period = '2025-03-01'",
    )
    .execute(&pool)
    .await
    .unwrap();
    let before = ca3(&app, &march).await["filed"].clone();
    assert_eq!(field(&before, "08")["vat"], "15");

    let payment =
        json!({"balance":{"key":"paid","collection_date":"2025-04-14","payment_method":"Transfer","gross":"90"}});
    assert_eq!(
        app.json("POST", &format!("{uri}/payments"), &payment).await.0,
        StatusCode::OK
    );
    let april = sales(&app, "2025-04-01").await;
    assert_eq!(april["vat_due"], "0");
    assert_eq!(april["review"], json!([]));
    assert_eq!(ca3(&app, &march).await["filed"], before);

    assert_eq!(sales(&app, "2025-02-01").await["vat_due"], "5");
    assert_eq!(ca3(&app, &february).await["sources_changed"], false);

    sqlx::query(
        "UPDATE monthly_returns SET figures = ARRAY[ROW('08',90)::declared_figure]
                 WHERE authority = 'tva' AND period = '2025-03-01'",
    )
    .execute(&pool)
    .await
    .unwrap();
    let review = sales(&app, "2025-04-01").await;
    assert_eq!(review["fields"], json!([]));
    assert_eq!(review["review"][0]["issue"], "prior_filing");

    sqlx::query(
        "UPDATE monthly_returns SET figures = ARRAY[ROW('08',75)::declared_figure]
                 WHERE authority = 'tva' AND period = '2025-03-01'",
    )
    .execute(&pool)
    .await
    .unwrap();
    let balance_id = app.get(&uri).await.1["receipt_ids"][1].clone();
    app.create(
        &format!("/api/receipts/{balance_id}/corrections"),
        &json!({"reason":"Corrected value date","receipt":receipt("2025-01-31","75","15","90")}),
    )
    .await;
    let backdated = sales(&app, "2025-01-01").await;
    assert_eq!(backdated["review"][0]["issue"], "prior_filing");
    assert_eq!(backdated["fields"], json!([]));
    assert_eq!(sales(&app, "2025-02-01").await["vat_due"], "5");
    assert_eq!(ca3(&app, &march).await["filed"], before);
}

#[sqlx::test(migrator = "acebau_database::MIGRATOR")]
async fn ca3_moves_a_corrected_collection_only_while_unfiled(pool: PgPool) {
    let app = business(pool, "2025-03-01").await;
    let row = app
        .create("/api/receipts", &receipt("2025-03-31", "100", "20", "120"))
        .await;
    let uri = format!("/api/receipts/{}/corrections", row["id"]);
    let march = declaration(&app, "2025-03-01").await;
    assert_eq!(sales(&app, "2025-03-01").await["vat_due"], "20");
    app.create(
        &uri,
        &json!({"reason":"Bank date","receipt":receipt("2025-04-01","100","20","120")}),
    )
    .await;
    assert_eq!(sales(&app, "2025-03-01").await["vat_due"], "0");
    assert_eq!(sales(&app, "2025-04-01").await["vat_due"], "20");
    let april = declaration(&app, "2025-04-01").await;
    file(&app, &april, "2025-05-04", "20", json!([{"field":"08","amount":"100"}])).await;
    let before = ca3(&app, &april).await["filed"].clone();
    app.create(
        &uri,
        &json!({"reason":"Corrected statement","receipt":receipt("2025-03-30","100","20","120")}),
    )
    .await;
    let draft = ca3(&app, &march).await;
    assert_eq!(draft["sales_review"][0]["issue"], "prior_filing");
    assert_eq!(draft["current"]["estimate"]["balance"], Value::Null);
    assert_eq!(ca3(&app, &april).await["filed"], before);
}

#[sqlx::test(migrator = "acebau_database::MIGRATOR")]
async fn ca3_checks_manually_reported_sales_after_a_correction(pool: PgPool) {
    let app = business(pool, "2025-03-01").await;
    let row = app
        .create("/api/receipts", &receipt("2025-03-31", "100", "10", "110"))
        .await;
    let march = declaration(&app, "2025-03-01").await;
    let draft = sales(&app, "2025-03-01").await;
    assert_eq!(draft["review"][0]["issue"], "unconfirmed_rate");
    assert_eq!(draft["fields"], json!([]));
    file(&app, &march, "2025-04-04", "20", json!([{"field":"08","amount":"100"}])).await;
    app.create(
        &format!("/api/receipts/{}/corrections", row["id"]),
        &json!({"reason":"Invoice and statement","receipt":receipt("2025-04-01","100","20","120")}),
    )
    .await;
    let april = sales(&app, "2025-04-01").await;
    assert_eq!(april["review"][0]["issue"], "prior_filing");
    assert_eq!(april["fields"], json!([]));
}
