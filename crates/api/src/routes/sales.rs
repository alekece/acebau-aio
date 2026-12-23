//! Sale facts shared by an invoice and its payments or kept on a standalone receipt.

use acebau_database::{
    Connection, Database, Record,
    models::{InvoiceId, ReceiptId, Sale, SaleFactsPatch},
};
use axum::extract::State;

use crate::{json::Json, path::Path, response::ErrorResponse};

type SaleRecord = Record<Sale>;

/// Reads the invoice's sale facts and VAT review.
#[utoipa::path(
    get, path = "/api/invoices/{invoice_id}/sale", tag = "invoices",
    params(("invoice_id" = InvoiceId, Path, description = "The invoice identifier")),
    responses(
        (status = OK, description = "The sale", body = SaleRecord),
        (status = NOT_FOUND, description = "Unknown invoice", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn invoice_sale(
    State(mut database): State<Database>,
    Path(id): Path<InvoiceId>,
) -> Result<Json<SaleRecord>, ErrorResponse> {
    Ok(Json(database.repository::<Sale>().fetch_by_id(id.into()).await?))
}

/// Revises an invoice's sale facts. Omitted values stay unchanged and null clears a fact.
#[utoipa::path(
    patch, path = "/api/invoices/{invoice_id}/sale", tag = "invoices",
    params(("invoice_id" = InvoiceId, Path, description = "The invoice identifier")),
    request_body = SaleFactsPatch,
    responses(
        (status = OK, description = "The revised sale", body = SaleRecord),
        (status = NOT_FOUND, description = "Unknown invoice", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "Malformed facts or inconsistent service timing", body = ErrorResponse),
        (status = CONFLICT, description = "Concurrent changes prevented the revision", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn revise_invoice_sale(
    State(mut database): State<Database>,
    Path(id): Path<InvoiceId>,
    Json(patch): Json<SaleFactsPatch>,
) -> Result<Json<SaleRecord>, ErrorResponse> {
    Ok(Json(database.repository::<Sale>().revise(id.into(), patch).await?))
}

/// Reads the sale facts and VAT review of the linked invoice or standalone receipt.
#[utoipa::path(
    get, path = "/api/receipts/{receipt_id}/sale", tag = "receipts",
    params(("receipt_id" = ReceiptId, Path, description = "The receipt identifier")),
    responses(
        (status = OK, description = "The sale", body = SaleRecord),
        (status = NOT_FOUND, description = "Unknown receipt", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn receipt_sale(
    State(mut database): State<Database>,
    Path(id): Path<ReceiptId>,
) -> Result<Json<SaleRecord>, ErrorResponse> {
    Ok(Json(database.repository::<Sale>().for_receipt(id).await?))
}

/// Revises a standalone receipt's sale facts. Omitted values stay unchanged and null clears a fact.
#[utoipa::path(
    patch, path = "/api/receipts/{receipt_id}/sale", tag = "receipts",
    params(("receipt_id" = ReceiptId, Path, description = "The receipt identifier")),
    request_body = SaleFactsPatch,
    responses(
        (status = OK, description = "The revised sale", body = SaleRecord),
        (status = NOT_FOUND, description = "Unknown receipt or payment linked to an invoice", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "Malformed facts or inconsistent service timing", body = ErrorResponse),
        (status = CONFLICT, description = "Concurrent changes prevented the revision", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn revise_receipt_sale(
    State(mut database): State<Database>,
    Path(id): Path<ReceiptId>,
    Json(patch): Json<SaleFactsPatch>,
) -> Result<Json<SaleRecord>, ErrorResponse> {
    Ok(Json(database.repository::<Sale>().revise(id.into(), patch).await?))
}

#[cfg(test)]
mod tests {
    use axum::http::StatusCode;
    use serde_json::{Value, json};
    use sqlx::PgPool;

    use crate::testing::TestApp;

    fn receipt() -> Value {
        json!({
            "issue_date":"2025-04-18", "collection_date":"2025-04-23", "vat_date":"2025-04-25",
            "customer":"Atelier Rose", "origin":"Store", "nature":"Sale",
            "activity":"Design", "payment_method":"Card",
            "net":"50", "vat":"0", "gross":"50"
        })
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn sale_vat_uses_the_established_date_even_after_collection(pool: PgPool) {
        let app = TestApp::new(pool);
        let entry = app.create("/api/receipts", &receipt()).await;
        let uri = format!("/api/receipts/{}", entry["id"]);
        let sale = format!("{uri}/sale");

        assert_eq!(app.get(&sale).await.1["review"], "missing_liability");
        app.set_business_dates(json!({"vat_liability":{"from":"2025-04-15"}}))
            .await;

        let legacy = app.get(&sale).await.1;

        assert_eq!(legacy["review"], "missing_sale_date");
        assert_eq!(legacy["facts"]["sale_date"], Value::Null);

        let earlier = app.json("PATCH", &sale, &json!({"sale_date":"2025-04-14"})).await;

        assert_eq!(earlier.0, StatusCode::OK, "{}", earlier.1);
        assert_eq!(earlier.1["review"], "outside_liability");
        assert_eq!(app.get(&uri).await.1, entry);
        assert_eq!(app.get("/api/receipts").await.1["totals"]["gross"], "50");

        app.set_business_dates(json!({"vat_liability":{"from":"2025-04-14"}}))
            .await;
        assert_eq!(app.get(&sale).await.1["review"], "missing_reason");
        app.set_business_dates(json!({"vat_liability":"exempt"})).await;
        assert_eq!(app.get(&sale).await.1["review"], "outside_liability");
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn sale_vat_is_shared_by_payments_without_changing_the_invoice(pool: PgPool) {
        let app = TestApp::new(pool);

        app.set_business_dates(json!({"vat_liability":{"from":"2025-04-15"}}))
            .await;

        let invoice = app
            .create(
                "/api/invoices",
                &json!({
                    "source":"Shop", "reference":"R15", "customer":"Atelier Rose", "activity":"Design",
                    "issue_date":"2025-04-18", "due_date":"2025-05-01",
                    "lines":[{"description":"Vases","net":"100","vat":"0"}],
                    "net":"100","vat":"0","gross":"100"
                }),
            )
            .await;

        let uri = format!("/api/invoices/{}", invoice["id"]);
        let sale = format!("{uri}/sale");

        app.upload("POST", &format!("{uri}/originals"), "sale.pdf", b"%PDF-1.7")
            .await;

        for key in ["first", "second"] {
            let payment = json!({"new":{"key":key,"receipt":receipt()}});
            let (status, body) = app.json("POST", &format!("{uri}/payments"), &payment).await;

            assert_eq!(status, StatusCode::OK, "{body}");
        }

        let original = app.get(&uri).await.1;
        let facts = json!({"sale_date":"2025-04-15","supply":"goods"});

        assert_eq!(original["original_ids"].as_array().unwrap().len(), 1);
        assert_eq!(app.json("PATCH", &sale, &facts).await.1["review"], "missing_reason");

        let reason =
            json!({"zero_vat_reason":"intra_community_supply","evidence":"Dispatch D12 and verified buyer VAT ID"});

        let saved = app.json("PATCH", &sale, &reason).await.1;

        assert_eq!(saved["review"], "documented");
        assert_eq!(saved["facts"]["sale_date"], "2025-04-15");
        assert_eq!(saved["facts"]["evidence"], reason["evidence"]);
        assert_eq!(app.get(&sale).await.1, saved);
        assert_eq!(app.get(&uri).await.1, original);
        assert_eq!(original["receipt_ids"].as_array().unwrap().len(), 2);

        for id in original["receipt_ids"].as_array().unwrap() {
            let payment = format!("/api/receipts/{id}/sale");

            assert_eq!(app.get(&payment).await.1, saved);
            assert_eq!(app.json("PATCH", &payment, &facts).await.0, StatusCode::NOT_FOUND);
        }
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn sale_vat_review_preserves_corrections_and_filed_lines(pool: PgPool) {
        let app = TestApp::new(pool);
        let entry = app.create("/api/receipts", &receipt()).await;
        let uri = format!("/api/receipts/{}", entry["id"]);
        let sale = format!("{uri}/sale");
        let settings = json!({"business_start":"2025-03-01","vat_liability":{"from":"2025-04-15"}});

        app.set_business_dates(settings).await;

        let (_, month) = app
            .json("POST", "/api/declarations", &json!({"period":"2025-04-01"}))
            .await;

        let tva = format!("/api/declarations/{}", month["declarations"][0]["id"]);
        let filing = json!({"filing_date":"2025-05-15","amount":"0","figures":[{"field":"E2","amount":"50"}]});

        app.create(&format!("{tva}/filing"), &filing).await;

        let filed = app.get(&tva).await;
        let facts = json!({"sale_date":"2025-04-16","supply":"services","zero_vat_reason":"service_outside_france"});

        assert_eq!(app.json("PATCH", &sale, &facts).await.1["review"], "missing_evidence");

        for invalid in [
            json!({"evidence":" "}),
            json!({"vat_date":"2025-04-16"}),
            json!({"debit_date":"2025-04-15"}),
        ] {
            assert_eq!(
                app.json("PATCH", &sale, &invalid).await.0,
                StatusCode::UNPROCESSABLE_ENTITY
            );
        }

        let evidence = json!({"evidence":"Contract R44 establishes service location and business customer status"});
        let saved = app.json("PATCH", &sale, &evidence).await.1;

        assert_eq!(saved["review"], "documented");
        assert_eq!(saved["facts"]["zero_vat_reason"], "service_outside_france");
        assert_eq!(app.get(&sale).await.1, saved);
        assert_eq!(app.get(&tva).await, filed);
        assert_eq!(app.get(&uri).await.1, entry);

        let mut corrected = receipt();

        corrected["vat"] = json!("10");
        corrected["gross"] = json!("60");

        app.create(
            &format!("{uri}/corrections"),
            &json!({"reason":"VAT charged","receipt":corrected}),
        )
        .await;

        let history = app.get(&format!("{uri}/history")).await;
        let after = app.get(&sale).await.1;

        assert_eq!(after["facts"], saved["facts"]);
        assert_eq!(after["review"], "inconsistent");

        let taxable = json!({"zero_vat_reason":null,"evidence":null,"service_timing":"debits"});

        assert_eq!(app.json("PATCH", &sale, &taxable).await.1["review"], "missing_timing");

        let debit = json!({"debit_date":"2025-04-19"});

        assert_eq!(app.json("PATCH", &sale, &debit).await.1["review"], "documented");
        assert_eq!(app.get(&format!("{uri}/history")).await, history);
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn sale_vat_distinguishes_fully_taxed_and_mixed_invoices(pool: PgPool) {
        let app = TestApp::new(pool);

        app.set_business_dates(json!({"vat_liability":{"from":"2025-04-15"}}))
            .await;

        for (line_vat, vat, gross, expected) in [("0", "10", "110", "unsupported"), ("10", "20", "120", "documented")] {
            let invoice = json!({
                "source":"Shop", "reference":gross, "customer":"Atelier Rose", "activity":"Design",
                "issue_date":"2025-04-18", "due_date":"2025-05-01",
                "lines":[{"description":"Vase","net":"50","vat":"10"},
                         {"description":"Bowl","net":"50","vat":line_vat}],
                "net":"100","vat":vat,"gross":gross
            });

            let created = app.create("/api/invoices", &invoice).await;
            let sale = format!("/api/invoices/{}/sale", created["id"]);
            let facts = json!({"sale_date":"2025-04-16","supply":"goods"});

            assert_eq!(app.json("PATCH", &sale, &facts).await.1["review"], expected);
            assert_eq!(
                app.json("PATCH", &sale, &json!({"service_timing":"collection"}))
                    .await
                    .0,
                StatusCode::UNPROCESSABLE_ENTITY
            );
        }
    }
}
