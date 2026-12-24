//! Statement rows and their classifications.

use acebau_database::{
    Connection, Database, Record,
    models::{BankClassification, BankMovement, BankMovementFilter, BankMovementId, PaidPurchase, Purchase},
    views::BankCandidate,
};
use axum::{extract::State, http::StatusCode};

use crate::{json::Json, path::Path, query::Query, response::ErrorResponse};

type BankMovementRecord = Record<BankMovement>;
type PurchaseRecord = Record<Purchase>;

/// Lists imported movements by descending booking date, including their original statement and row.
#[utoipa::path(
    get, path = "/api/bank-movements", tag = "bank",
    params(BankMovementFilter),
    responses(
        (status = OK, description = "The selected movements", body = Vec<BankMovementRecord>),
        (status = UNPROCESSABLE_ENTITY, description = "A query parameter is malformed", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn list_bank_movements(
    State(mut database): State<Database>,
    Query(filter): Query<BankMovementFilter>,
) -> Result<Json<Vec<BankMovementRecord>>, ErrorResponse> {
    Ok(Json(database.repository::<BankMovement>().find(filter).await?))
}

/// Lists all unused payments for the full signed euro amount. Classified movements have no candidates.
#[utoipa::path(
    get, path = "/api/bank-movements/{movement_id}/candidates", tag = "bank",
    params(("movement_id" = BankMovementId, Path, description = "The imported movement")),
    responses(
        (status = OK, description = "The matching payments", body = Vec<BankCandidate>),
        (status = NOT_FOUND, description = "Unknown movement", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn list_bank_candidates(
    State(mut database): State<Database>,
    Path(id): Path<BankMovementId>,
) -> Result<Json<Vec<BankCandidate>>, ErrorResponse> {
    Ok(Json(database.repository::<BankMovement>().candidates(id).await?))
}

/// Classifies a movement without recording another payment. Return it to unclassified before changing a decision.
#[utoipa::path(
    put, path = "/api/bank-movements/{movement_id}/classification", tag = "bank",
    params(("movement_id" = BankMovementId, Path, description = "The imported movement")),
    request_body = BankClassification,
    responses(
        (status = OK, description = "The movement with its current classification", body = BankMovementRecord),
        (status = NOT_FOUND, description = "Unknown movement or record", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "Invalid or conflicting classification, unmatched amount or direction, duplicate payment or unsettled return", body = ErrorResponse),
        (status = CONFLICT, description = "Concurrent changes prevented classification", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn classify_bank_movement(
    State(mut database): State<Database>,
    Path(id): Path<BankMovementId>,
    Json(classification): Json<BankClassification>,
) -> Result<Json<BankMovementRecord>, ErrorResponse> {
    Ok(Json(
        database
            .repository::<BankMovement>()
            .classify(id, classification)
            .await?,
    ))
}

/// Records a purchase and matches it to an unclassified euro debit for its exact total including taxes.
#[utoipa::path(
    post, path = "/api/bank-movements/{movement_id}/purchase", tag = "bank",
    params(("movement_id" = BankMovementId, Path, description = "The imported debit")),
    request_body = PaidPurchase,
    responses(
        (status = CREATED, description = "The purchase matched to the debit", body = PurchaseRecord),
        (status = NOT_FOUND, description = "Unknown movement", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "Invalid or duplicate purchase, classified movement or unmatched euro debit", body = ErrorResponse),
        (status = CONFLICT, description = "Concurrent changes prevented the match", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn create_bank_purchase(
    State(mut database): State<Database>,
    Path(id): Path<BankMovementId>,
    Json(purchase): Json<PaidPurchase>,
) -> Result<(StatusCode, Json<PurchaseRecord>), ErrorResponse> {
    let record = database
        .repository::<BankMovement>()
        .record_purchase(id, &purchase)
        .await?;

    Ok((StatusCode::CREATED, Json(record)))
}

#[cfg(test)]
mod tests {
    use axum::http::StatusCode;
    use serde_json::{Value, json};
    use sqlx::PgPool;

    use crate::{routes::bank::tests::import_month, testing::TestApp};

    const MOVEMENTS: &str = "/api/bank-movements";

    async fn movements(app: &TestApp, query: &str) -> Vec<Value> {
        let (status, body) = app.get(&format!("{MOVEMENTS}?{query}")).await;

        assert_eq!(status, StatusCode::OK, "{body}");

        serde_json::from_value(body).unwrap()
    }

    async fn candidates(app: &TestApp, movement: &Value) -> Vec<Value> {
        let uri = format!("{MOVEMENTS}/{}/candidates", movement["id"]);
        let (status, body) = app.get(&uri).await;

        assert_eq!(status, StatusCode::OK, "{body}");

        serde_json::from_value(body).unwrap()
    }

    async fn classify(app: &TestApp, movement: &Value, classification: Value, expected: StatusCode) -> Value {
        let uri = format!("{MOVEMENTS}/{}/classification", movement["id"]);
        let (status, record) = app.json("PUT", &uri, &classification).await;

        assert_eq!(status, expected, "{record}");

        if expected == StatusCode::OK {
            let mut updated = movement.clone();

            updated["classification"] = classification;
            assert_eq!(record, updated);
        } else if expected == StatusCode::UNPROCESSABLE_ENTITY {
            assert_eq!(record["code"], "invalid_input");
        }

        record
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn matching_an_invoice_collection_keeps_the_balance_and_book_intact(pool: PgPool) {
        let app = TestApp::with_file_limit(pool, "16 KiB");
        let file = import_month(&app).await;
        let mut receipt = json!({
            "collection_date":"2030-02-01","customer":"Lodge","activity":"Design","origin":"Store",
            "nature":"Sale","payment_method":"Transfer","net":"100","vat":"20","gross":"120"
        });

        let other = app.create("/api/receipts", &receipt).await;
        let entry = app.create("/api/receipts", &receipt).await;
        let invoice = json!({
            "source":"Orbit","customer":"Lodge","activity":"Design","reference":"FAC-100",
            "issue_date":"2030-01-03","due_date":"2030-01-31",
            "lines":[{"description":"Frame","net":"100","vat":"20"}],
            "net":"100","vat":"20","gross":"120"
        });

        let invoice = app.create("/api/invoices", &invoice).await;
        let uri = format!("/api/invoices/{}", invoice["id"]);
        let payment = json!({"existing":{"receipt_id":entry["id"]}});
        let (status, paid) = app.json("POST", &format!("{uri}/payments"), &payment).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(paid["outstanding"], "0");

        let book = app.get("/api/receipts").await;
        let credit = &movements(&app, "search=fac-100").await[0];
        let choice = json!({"receipt":entry["id"]});
        let linked = format!("receipt_id={}", entry["id"]);

        assert_eq!(credit["classification"], "unclassified");
        assert_eq!(credit["amount"], "120.00");
        assert_eq!(credit["file_id"], file);
        assert_eq!(credit["page"], 1);
        assert_eq!(credit["row_number"], 1);
        assert_eq!(book.1["page"]["total"], 2);

        assert_eq!(
            app.get(&format!("{MOVEMENTS}/0/candidates")).await.0,
            StatusCode::NOT_FOUND
        );
        assert_eq!(
            candidates(&app, credit).await,
            [
                json!({
                    "kind":"receipt","id":other["id"],"date":"2030-02-01",
                    "amount":"120","customer":"Lodge","reference":null
                }),
                json!({
                    "kind":"receipt","id":entry["id"],"date":"2030-02-01",
                    "amount":"120","customer":"Lodge","reference":"FAC-100"
                }),
            ]
        );
        assert_eq!(app.get(&uri).await.1, paid);
        assert_eq!(app.get("/api/receipts").await, book);

        classify(&app, credit, json!({"receipt":0}), StatusCode::NOT_FOUND).await;

        let matched = classify(&app, credit, choice.clone(), StatusCode::OK).await;

        assert!(candidates(&app, credit).await.is_empty());
        assert_eq!(classify(&app, credit, choice.clone(), StatusCode::OK).await, matched);
        classify(
            &app,
            credit,
            json!({"receipt":other["id"]}),
            StatusCode::UNPROCESSABLE_ENTITY,
        )
        .await;
        assert_eq!(movements(&app, &linked).await, [matched]);

        receipt["gross"] = json!("119.99");
        receipt["net"] = json!("99.99");

        let correction = json!({"reason":"Changed total","receipt":receipt});
        let corrections = format!("/api/receipts/{}/corrections", entry["id"]);

        assert_eq!(
            app.json("POST", &corrections, &correction).await.0,
            StatusCode::UNPROCESSABLE_ENTITY
        );

        for decision in [json!("unclassified"), choice, json!("unclassified")] {
            classify(&app, credit, decision, StatusCode::OK).await;
            assert_eq!(app.get(&uri).await.1, paid);
            assert_eq!(app.get("/api/receipts").await, book);
        }

        assert!(movements(&app, &linked).await.is_empty());
        assert_eq!(candidates(&app, credit).await.len(), 2);
        app.create(&corrections, &correction).await;
        assert_eq!(candidates(&app, credit).await.len(), 1);
        classify(
            &app,
            credit,
            json!({"receipt":entry["id"]}),
            StatusCode::UNPROCESSABLE_ENTITY,
        )
        .await;
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn identical_debits_need_distinct_purchases_that_still_balance_after_corrections(pool: PgPool) {
        let app = TestApp::with_file_limit(pool, "16 KiB");
        let file = import_month(&app).await;
        let debits = movements(&app, "search=azur").await;

        assert_eq!(debits.len(), 2);
        assert_ne!(debits[0]["id"], debits[1]["id"]);
        assert_eq!(debits[0]["row_number"], 3);
        assert_eq!(debits[1]["row_number"], 2);

        let mut purchase = json!({
            "supplier":"Azur","reference":"A12","issue_date":"2030-02-02","payment_date":"2030-02-02",
            "category":"Supplies","payment_method":"Card","net":"12.50","vat":"0","other_taxes":"0",
            "gross":"12.50","professional_share":"1","vat_status":"pending","retained_vat":"0"
        });

        let entry = app.create("/api/purchases", &purchase).await;
        let book = app.get("/api/purchases").await;
        let choice = json!({"purchase":entry["id"]});
        let available = [json!({
            "kind":"purchase","id":entry["id"],"date":"2030-02-02",
            "amount":"-12.50","supplier":"Azur","reference":"A12"
        })];

        assert_eq!(candidates(&app, &debits[1]).await, available);

        let matched = classify(&app, &debits[0], choice.clone(), StatusCode::OK).await;

        assert!(candidates(&app, &debits[1]).await.is_empty());
        classify(&app, &debits[1], choice.clone(), StatusCode::UNPROCESSABLE_ENTITY).await;
        assert_eq!(import_month(&app).await, file);
        assert_eq!(movements(&app, "unclassified=false").await, [matched]);
        assert_eq!(
            movements(&app, "search=azur&unclassified=true").await,
            [debits[1].clone()]
        );
        assert_eq!(app.get("/api/purchases").await, book);

        let corrections = format!("/api/purchases/{}/corrections", entry["id"]);

        purchase["reference"] = json!("A13");
        app.create(&corrections, &json!({"purchase":purchase,"reason":"Reference"}))
            .await;
        purchase["net"] = json!("12.501");
        purchase["gross"] = json!("12.501");

        let correction = json!({"purchase":purchase,"reason":"Amount"});

        assert_eq!(
            app.json("POST", &corrections, &correction).await.0,
            StatusCode::UNPROCESSABLE_ENTITY
        );
        assert_eq!(app.get("/api/purchases").await.1["totals"], book.1["totals"]);
        classify(&app, &debits[0], json!("unclassified"), StatusCode::OK).await;
        assert_eq!(candidates(&app, &debits[1]).await[0]["reference"], "A13");
        app.create(&corrections, &correction).await;
        assert!(candidates(&app, &debits[1]).await.is_empty());
        classify(&app, &debits[0], choice, StatusCode::UNPROCESSABLE_ENTITY).await;
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn account_filters_reject_invalid_identifiers(pool: PgPool) {
        let app = TestApp::new(pool);

        for query in [
            "iban=FR0000000000000000000000000",
            "iban=invalid",
            "iban=FR76+0000+0000+0000+0000+0000+000",
            "currency=eur",
            "currency=EU",
            "currency=123",
        ] {
            let (status, body) = app.get(&format!("{MOVEMENTS}?{query}")).await;

            assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{query}: {body}");
        }
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn transfers_ignores_and_owner_movements_are_reversible_and_leave_both_books_empty(pool: PgPool) {
        let app = TestApp::with_file_limit(pool, "16 KiB");
        let file = import_month(&app).await;
        let transfers = movements(&app, "search=vir-001").await;

        assert_eq!(transfers.len(), 2);

        let credit = &transfers[0];
        let debit = &transfers[1];
        let account = format!("iban={}&currency=EUR", debit["iban"].as_str().unwrap());

        assert_eq!(credit["amount"], "50.00");
        assert_eq!(debit["amount"], "-50.00");
        assert_eq!(movements(&app, &account).await.len(), 14);
        assert!(movements(&app, "currency=USD").await.is_empty());

        for row in &transfers {
            assert_eq!(row["file_id"], file);

            for category in ["reserve_transfer", "ignored"] {
                let classified = classify(&app, row, json!({"category":category}), StatusCode::OK).await;

                assert_eq!(movements(&app, "unclassified=false").await, [classified]);
                classify(&app, row, json!("unclassified"), StatusCode::OK).await;
                assert_eq!(movements(&app, "search=vir-001&unclassified=true").await, transfers);
            }
        }

        let withdrawal = json!({"category":"owner_withdrawal"});
        let contribution = json!({"category":"owner_contribution"});

        classify(&app, credit, withdrawal.clone(), StatusCode::UNPROCESSABLE_ENTITY).await;
        classify(&app, debit, contribution.clone(), StatusCode::UNPROCESSABLE_ENTITY).await;
        classify(&app, credit, contribution, StatusCode::OK).await;
        classify(&app, debit, withdrawal, StatusCode::OK).await;

        for book in ["/api/receipts", "/api/purchases"] {
            assert_eq!(app.get(book).await.1["page"]["total"], 0);
        }
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn only_confirmed_settlements_match_the_corresponding_debit_or_credit(pool: PgPool) {
        let app = TestApp::with_file_limit(pool, "16 KiB");

        import_month(&app).await;

        let transfers = movements(&app, "search=vir-001").await;

        app.set_business_dates(json!({"business_start":"2020-01-01","vat_liability":{"from":"2020-01-01"}}))
            .await;

        let month = json!({"period":"2020-12-01"});
        let (status, returns) = app.json("POST", "/api/declarations", &month).await;

        assert_eq!(status, StatusCode::OK);

        for (index, amount, settlement) in [
            (0, "-50", json!({"credit":"2030-02-27"})),
            (1, "50", json!({"payment":"2030-02-27"})),
        ] {
            let id = &returns["declarations"][index]["id"];
            let uri = format!("/api/declarations/{id}");
            let filing = json!({"filing_date":"2030-01-15","amount":amount,"figures":[]});
            let choice = json!({"settlement":id});

            app.create(&format!("{uri}/filing"), &filing).await;
            classify(
                &app,
                &transfers[index],
                choice.clone(),
                StatusCode::UNPROCESSABLE_ENTITY,
            )
            .await;
            assert!(candidates(&app, &transfers[index]).await.is_empty());
            app.create(&format!("{uri}/settlement"), &settlement).await;

            let before = app.get(&uri).await;

            assert_eq!(
                candidates(&app, &transfers[index]).await,
                [json!({
                    "kind":"settlement", "id":id, "date":"2030-02-27", "amount":if index == 0 { "50" } else { "-50" },
                    "period":"2020-12-01", "authority":returns["declarations"][index]["authority"]
                })]
            );
            assert!(
                candidates(&app, &transfers[1 - index])
                    .await
                    .iter()
                    .all(|candidate| candidate["id"] != *id)
            );

            classify(
                &app,
                &transfers[1 - index],
                choice.clone(),
                StatusCode::UNPROCESSABLE_ENTITY,
            )
            .await;
            classify(&app, &transfers[index], choice.clone(), StatusCode::OK).await;

            if index == 0 {
                let other = &movements(&app, "search=fac-101").await[0];
                assert!(candidates(&app, other).await.is_empty());
                classify(&app, other, choice, StatusCode::UNPROCESSABLE_ENTITY).await;
            }

            assert_eq!(app.get(&uri).await, before);
            classify(&app, &transfers[index], json!("unclassified"), StatusCode::OK).await;
        }
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn a_purchase_and_its_debit_are_recorded_together(pool: PgPool) {
        let app = TestApp::with_file_limit(pool.clone(), "16 KiB");

        import_month(&app).await;
        sqlx::query("UPDATE bank_movements SET amount = sign(amount) * 80.40 WHERE description LIKE '%VIR-001%'")
            .execute(&pool)
            .await
            .unwrap();

        let transfers = movements(&app, "search=vir-001").await;
        let credit = format!("{MOVEMENTS}/{}/purchase", transfers[0]["id"]);
        let debit = format!("{MOVEMENTS}/{}/purchase", transfers[1]["id"]);

        let rejected = async |uri: &str, purchase: &Value| {
            let book = app.get("/api/purchases").await;
            let before = movements(&app, "search=vir-001").await;
            let (status, error) = app.json("POST", uri, purchase).await;

            assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{error}");
            assert_eq!(error["code"], "invalid_input");
            assert_eq!(app.get("/api/purchases").await, book);
            assert_eq!(movements(&app, "search=vir-001").await, before);
        };

        let mut purchase = json!({
            "supplier":"Azur","reference":"A27","issue_date":"2030-02-27","payment_date":"2030-02-27",
            "category":"Supplies","payment_method":"Transfer","net":"67","vat":"13","other_taxes":"0",
            "gross":"80","professional_share":"1","vat_status":"pending","retained_vat":"0"
        });

        assert_eq!(transfers[0]["amount"], "80.40");
        assert_eq!(transfers[1]["amount"], "-80.40");
        rejected(&debit, &purchase).await;

        purchase["gross"] = json!("80.40");
        purchase["vat"] = json!("13.40");

        for field in ["net", "vat"] {
            let mut incomplete = purchase.clone();

            incomplete.as_object_mut().unwrap().remove(field);
            rejected(&debit, &incomplete).await;
        }

        purchase["other_taxes"] = json!("0.01");
        rejected(&debit, &purchase).await;
        purchase["other_taxes"] = json!("0");

        rejected(&credit, &purchase).await;

        let entry = app.create(&debit, &purchase).await;
        let book = app.get("/api/purchases").await;
        let mut matched = transfers;

        matched[1]["classification"] = json!({"purchase":entry["id"]});
        assert_eq!(book.1["page"]["records"], json!([entry]));
        assert_eq!(movements(&app, "search=vir-001").await, matched);

        rejected(&debit, &purchase).await;
        purchase["reference"] = json!("A28");
        rejected(&debit, &purchase).await;
    }
}
