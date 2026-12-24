//! The receipts book and the history of each collection.

use acebau_database::{
    Connection, Database, PageQuery, Record,
    models::{Receipt, ReceiptBook, ReceiptCorrection, ReceiptEntry, ReceiptFilter, ReceiptId},
};
use axum::{extract::State, http::StatusCode};

use crate::{json::Json, path::Path, query::Query, response::ErrorResponse};

type ReceiptRecord = Record<Receipt>;

/// Lists collections by descending collection date with totals over the whole selection.
#[utoipa::path(
    get, path = "/api/receipts", tag = "receipts",
    params(ReceiptFilter, PageQuery),
    responses(
        (status = OK, description = "The selected receipts and their totals", body = ReceiptBook),
        (status = UNPROCESSABLE_ENTITY, description = "A query parameter is malformed or an offset comes without a limit", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn list_receipts(
    State(mut database): State<Database>,
    Query(filter): Query<ReceiptFilter>,
    Query(page): Query<PageQuery>,
) -> Result<Json<ReceiptBook>, ErrorResponse> {
    Ok(Json(database.repository::<Receipt>().book(filter, page).await?))
}

/// Records money received without creating an invoice or an outstanding balance.
#[utoipa::path(
    post, path = "/api/receipts", tag = "receipts",
    request_body = Receipt,
    responses(
        (status = CREATED, description = "The collection", body = ReceiptRecord),
        (status = UNPROCESSABLE_ENTITY, description = "The body is malformed or amounts do not balance", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn create_receipt(
    State(mut database): State<Database>,
    Json(receipt): Json<Receipt>,
) -> Result<(StatusCode, Json<ReceiptRecord>), ErrorResponse> {
    let record = database.repository::<Receipt>().collect(&receipt).await?;

    Ok((StatusCode::CREATED, Json(record)))
}

/// Reads the current values of a collection.
#[utoipa::path(
    get, path = "/api/receipts/{receipt_id}", tag = "receipts",
    params(("receipt_id" = ReceiptId, Path, description = "The collection's identifier")),
    responses(
        (status = OK, description = "The current collection", body = ReceiptRecord),
        (status = NOT_FOUND, description = "No collection has this identifier", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn get_receipt(
    State(mut database): State<Database>,
    Path(id): Path<ReceiptId>,
) -> Result<Json<ReceiptRecord>, ErrorResponse> {
    Ok(Json(database.repository::<Receipt>().fetch_by_id(id).await?))
}

/// Reads the original collection followed by each correction in recording order.
#[utoipa::path(
    get, path = "/api/receipts/{receipt_id}/history", tag = "receipts",
    params(("receipt_id" = ReceiptId, Path, description = "The collection's identifier")),
    responses(
        (status = OK, description = "The original and all corrections", body = Vec<ReceiptEntry>),
        (status = NOT_FOUND, description = "No collection has this identifier", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn receipt_history(
    State(mut database): State<Database>,
    Path(id): Path<ReceiptId>,
) -> Result<Json<Vec<ReceiptEntry>>, ErrorResponse> {
    Ok(Json(database.repository::<Receipt>().history(id).await?))
}

/// Records a dated correction with all replacement values and a reason.
#[utoipa::path(
    post, path = "/api/receipts/{receipt_id}/corrections", tag = "receipts",
    params(("receipt_id" = ReceiptId, Path, description = "The collection's identifier")),
    request_body = ReceiptCorrection,
    responses(
        (status = CREATED, description = "The corrected collection", body = ReceiptRecord),
        (status = NOT_FOUND, description = "No collection has this identifier", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "The body is malformed, the reason is blank, amounts do not balance or the correction conflicts with the invoice or a bank movement", body = ErrorResponse),
        (status = CONFLICT, description = "Concurrent changes prevented the correction", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn correct_receipt(
    State(mut database): State<Database>,
    Path(id): Path<ReceiptId>,
    Json(correction): Json<ReceiptCorrection>,
) -> Result<(StatusCode, Json<ReceiptRecord>), ErrorResponse> {
    let record = database.repository::<Receipt>().correct(id, &correction).await?;

    Ok((StatusCode::CREATED, Json(record)))
}

#[cfg(test)]
mod tests {
    use axum::http::StatusCode;
    use serde_json::{Value, json};
    use sqlx::PgPool;

    use crate::testing::TestApp;

    fn receipt() -> Value {
        json!({
            "issue_date":"2026-01-21", "collection_date":"2026-02-04", "vat_date":"2026-03-01",
            "customer":"Martin", "reference":null, "origin":"Store", "nature":"Sale",
            "activity":"Design", "payment_method":"Card",
            "net":"10", "vat":"2", "gross":"12"
        })
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn an_overlong_cell_exceeds_the_excel_limit(pool: PgPool) {
        let app = TestApp::new(pool);
        let mut entry = receipt();

        entry["customer"] = json!("a".repeat(32768));
        app.create("/api/receipts", &entry).await;

        assert_eq!(
            app.get("/api/receipts/export").await.0,
            StatusCode::UNPROCESSABLE_ENTITY
        );
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn receipts_count_only_the_latest_values_by_collection_date(pool: PgPool) {
        let app = TestApp::new(pool);
        let created = app.create("/api/receipts", &receipt()).await;
        let uri = format!("/api/receipts/{}", created["id"]);
        let mut corrected = receipt();

        corrected["net"] = json!("10.05");
        corrected["vat"] = json!("2.01");
        corrected["gross"] = json!("12.06");

        let updated = app
            .create(
                &format!("{uri}/corrections"),
                &json!({"receipt":corrected, "reason":"Transcription"}),
            )
            .await;

        assert_eq!(updated["id"], created["id"]);
        assert_eq!(app.get(&uri).await, (StatusCode::OK, updated.clone()));

        let (status, history) = app.get(&format!("{uri}/history")).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(history.as_array().unwrap().len(), 2);
        assert_eq!(history[0]["receipt"], receipt());
        assert_eq!(history[0]["reason"], Value::Null);
        assert_eq!(history[1]["receipt"], corrected);
        assert_eq!(history[1]["reason"], "Transcription");
        assert!(history[1]["recorded_on"].is_string());

        let mut other = receipt();

        other["activity"] = json!("Consulting");
        other["reference"] = json!("ABC-123");

        let second = app.create("/api/receipts", &other).await;
        let (_, january) = app.get("/api/receipts?from=2026-01-01&to=2026-01-31").await;

        assert_eq!(january["page"]["total"], 0);
        assert_eq!(january["totals"], json!({"net":"0","vat":"0","gross":"0"}));

        for (offset, records) in [(0, json!([second])), (1, json!([updated])), (2, json!([]))] {
            let (status, book) = app
                .get(&format!(
                    "/api/receipts?from=2026-02-01&to=2026-02-28&limit=1&offset={offset}"
                ))
                .await;

            assert_eq!(status, StatusCode::OK, "{book}");
            assert_eq!(book["page"]["records"], records);
            assert_eq!(book["page"]["total"], 2);
            assert_eq!(book["page"]["next"], if offset == 0 { json!(1) } else { Value::Null });
            assert_eq!(book["totals"], json!({"net":"20.05","vat":"4.01","gross":"24.06"}));
        }

        let mut outside = receipt();

        outside["customer"] = json!("Outside");
        outside["collection_date"] = json!("2026-03-01");
        app.create("/api/receipts", &outside).await;
        app.assert_workbook(
            "/api/receipts/export?from=2026-02-01&to=2026-02-28&limit=1&offset=1",
            &[
                ("D1", "Correction reason"),
                ("F1", "Collection date"),
                ("E2", "ABC-123"),
                ("L2", "Consulting"),
                ("A3", "1"),
                ("B3", "2"),
                ("D3", "Transcription"),
                ("F3", "2026-02-04"),
                ("P3", "12.06"),
                ("N4", "20.05"),
                ("O4", "4.01"),
                ("P4", "24.06"),
            ],
        )
        .await;
        app.assert_workbook(
            "/api/receipts/export?from=2026-02-01&to=2026-02-28&language=fr",
            &[("F1", "Encaissement"), ("E2", "ABC-123"), ("P4", "24.06")],
        )
        .await;

        let (_, book) = app
            .get("/api/receipts?activity=Design&search=mart&payment_method=Card&origin=Store&nature=Sale")
            .await;

        assert_eq!(book["page"]["records"], json!([updated]));
        assert_eq!(book["totals"]["gross"], "12.06");
        assert_eq!(
            app.get("/api/receipts?search=abc").await.1["page"]["records"],
            json!([second])
        );
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn receipt_search_rejects_nul(pool: PgPool) {
        let app = TestApp::new(pool);
        let (status, error) = app.get("/api/receipts?search=%00").await;

        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(error["code"], "invalid_input");
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn invalid_receipts_and_corrections_leave_the_book_intact(pool: PgPool) {
        let app = TestApp::new(pool);
        let created = app.create("/api/receipts", &receipt()).await;
        let uri = format!("/api/receipts/{}", created["id"]);
        let mut invalid = receipt();

        invalid["gross"] = json!("11.99");

        assert_eq!(
            app.json("POST", "/api/receipts", &invalid).await.0,
            StatusCode::UNPROCESSABLE_ENTITY
        );

        for body in [
            json!({"receipt":invalid,"reason":"Typo"}),
            json!({"receipt":receipt(),"reason":" "}),
        ] {
            assert_eq!(
                app.json("POST", &format!("{uri}/corrections"), &body).await.0,
                StatusCode::UNPROCESSABLE_ENTITY
            );
        }

        let correction = json!({"receipt":receipt(),"reason":"Typo"});

        assert_eq!(
            app.json("POST", "/api/receipts/0/corrections", &correction).await.0,
            StatusCode::NOT_FOUND
        );
        assert_eq!(app.get("/api/receipts/0/history").await.0, StatusCode::NOT_FOUND);
        assert_eq!(app.get(&format!("{uri}/history")).await.1.as_array().unwrap().len(), 1);
        assert_eq!(app.get("/api/receipts").await.1["page"]["records"], json!([created]));
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn receipt_totals_can_exceed_the_capacity_of_a_single_amount(pool: PgPool) {
        let app = TestApp::new(pool);
        let mut large = receipt();

        large["net"] = json!("40000000000000000000000000000");
        large["vat"] = json!("0");
        large["gross"] = large["net"].clone();

        app.create("/api/receipts", &large).await;
        app.create("/api/receipts", &large).await;

        let (status, book) = app.get("/api/receipts?limit=1").await;

        assert_eq!(status, StatusCode::OK, "{book}");
        assert_eq!(book["totals"]["gross"], "80000000000000000000000000000");

        let (status, overview) = app.get("/api/accounting?year=2026&month=2").await;

        assert_eq!(status, StatusCode::OK, "{overview}");
        assert_eq!(overview["totals"]["turnover"], "80000000000000000000000000000");
        assert_eq!(
            overview["monthly"][0]["activities"][0]["turnover"],
            overview["totals"]["turnover"]
        );
        app.assert_workbook(
            "/api/receipts/export",
            &[
                ("P2", "40000000000000000000000000000"),
                ("P4", "80000000000000000000000000000"),
            ],
        )
        .await;
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn moving_a_receipt_out_of_a_period_removes_it_from_that_selection(pool: PgPool) {
        let app = TestApp::new(pool);
        let created = app.create("/api/receipts", &receipt()).await;
        let uri = format!("/api/receipts/{}/corrections", created["id"]);
        let mut moved = receipt();

        moved["collection_date"] = json!("2026-03-01");

        app.create(&uri, &json!({ "receipt": moved, "reason": "Bank statement" }))
            .await;

        let (_, before) = app.get("/api/receipts?to=2026-02-28").await;
        let (_, after) = app.get("/api/receipts?from=2026-03-01").await;

        assert_eq!(before["page"]["total"], 0);
        assert_eq!(before["totals"]["gross"], "0");
        assert_eq!(after["page"]["total"], 1);
        assert_eq!(after["totals"]["gross"], "12");
    }
}
