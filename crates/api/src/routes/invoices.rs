//! Issued invoices and the amounts still due.

use acebau_database::{
    Connection, Database, Record,
    models::{CreditNote, DocumentPurpose, File, FinancialDocument, Invoice, InvoiceId, InvoicePayment, IssuedInvoice},
};
use axum::{extract::State, http::StatusCode};

use crate::{
    file::{FileLibrary, FileUpload},
    json::{Json, JsonFile},
    multipart::FileForm,
    path::Path,
    response::ErrorResponse,
};

type InvoiceRecord = Record<Invoice>;
type FileRecord = Record<File>;

/// Lists invoices in due date order.
#[utoipa::path(
    get, path = "/api/invoices", tag = "invoices",
    responses(
        (status = OK, description = "The invoices", body = Vec<InvoiceRecord>),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn list_invoices(State(mut database): State<Database>) -> Result<Json<Vec<InvoiceRecord>>, ErrorResponse> {
    Ok(Json(database.repository::<Invoice>().fetch_all().await?))
}

/// Records an externally issued invoice.
#[utoipa::path(
    post, path = "/api/invoices", tag = "invoices",
    request_body = IssuedInvoice,
    responses(
        (status = CREATED, description = "The invoice", body = InvoiceRecord),
        (status = UNPROCESSABLE_ENTITY, description = "Malformed or inconsistent invoice, or duplicate source and reference", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn register_invoice(
    State(mut database): State<Database>,
    Json(body): Json<IssuedInvoice>,
) -> Result<(StatusCode, Json<InvoiceRecord>), ErrorResponse> {
    Ok((
        StatusCode::CREATED,
        Json(database.repository::<Invoice>().register(&body).await?),
    ))
}

/// Reads an invoice and its current balance.
#[utoipa::path(
    get, path = "/api/invoices/{invoice_id}", tag = "invoices",
    params(("invoice_id" = InvoiceId, Path, description = "The invoice identifier")),
    responses(
        (status = OK, description = "The invoice", body = InvoiceRecord),
        (status = NOT_FOUND, description = "Unknown invoice", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn get_invoice(
    State(mut database): State<Database>,
    Path(id): Path<InvoiceId>,
) -> Result<Json<InvoiceRecord>, ErrorResponse> {
    Ok(Json(database.repository::<Invoice>().fetch_by_id(id).await?))
}

/// Reduces the balance without adding a receipt.
#[utoipa::path(
    post, path = "/api/invoices/{invoice_id}/credits", tag = "invoices",
    params(("invoice_id" = InvoiceId, Path, description = "The invoice identifier")),
    request_body = CreditNote,
    responses(
        (status = OK, description = "The invoice", body = InvoiceRecord),
        (status = NOT_FOUND, description = "Unknown invoice", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "Malformed, duplicate or inconsistent credit note", body = ErrorResponse),
        (status = CONFLICT, description = "Concurrent changes prevented the update", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn credit_invoice(
    State(mut database): State<Database>,
    Path(id): Path<InvoiceId>,
    Json(body): Json<CreditNote>,
) -> Result<Json<InvoiceRecord>, ErrorResponse> {
    Ok(Json(database.repository::<Invoice>().credit(id, &body).await?))
}

/// Applies one receipt. Repeat a new payment with the same key and values to retrieve the current invoice.
#[utoipa::path(
    post, path = "/api/invoices/{invoice_id}/payments", tag = "invoices",
    params(("invoice_id" = InvoiceId, Path, description = "The invoice identifier")),
    request_body = InvoicePayment,
    responses(
        (status = OK, description = "The invoice", body = InvoiceRecord),
        (status = NOT_FOUND, description = "Unknown invoice or receipt", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "Malformed or inconsistent payment, or key already used for a different payment", body = ErrorResponse),
        (status = CONFLICT, description = "Concurrent changes prevented the update", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn pay_invoice(
    State(mut database): State<Database>,
    Path(id): Path<InvoiceId>,
    Json(body): Json<InvoicePayment>,
) -> Result<Json<InvoiceRecord>, ErrorResponse> {
    Ok(Json(database.repository::<Invoice>().pay(id, body).await?))
}

/// Retains an invoice original or replacement. Earlier versions remain downloadable.
#[utoipa::path(
    post, path = "/api/invoices/{invoice_id}/originals", tag = "invoices",
    params(("invoice_id" = InvoiceId, Path, description = "The invoice identifier")),
    request_body(content((FileForm = "multipart/form-data"), (JsonFile = "application/json"))),
    responses(
        (status = CREATED, description = "The new current file", body = FileRecord),
        (status = NOT_FOUND, description = "Unknown invoice", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "Invalid upload or file other than PDF, JPEG or PNG", body = ErrorResponse),
        (status = PAYLOAD_TOO_LARGE, description = "The upload exceeds the size limit", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database or storage cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn upload_original(
    State(file_library): State<FileLibrary>,
    State(mut database): State<Database>,
    Path(id): Path<InvoiceId>,
    upload: FileUpload,
) -> Result<(StatusCode, Json<FileRecord>), ErrorResponse> {
    let file = file_library.receive(upload).await?;

    let document = FinancialDocument {
        purpose: DocumentPurpose::SalesInvoice,
        record_id: id.0,
    };

    let original = file_library.create(&mut database, file, None, Some(document)).await?;

    Ok((StatusCode::CREATED, Json(original)))
}

#[cfg(test)]
mod tests {
    use axum::{
        body::Body,
        http::{Request, StatusCode},
    };
    use serde_json::{Value, json};
    use sqlx::PgPool;

    use crate::testing::TestApp;

    fn invoice() -> Value {
        json!({"source":"Orbit","customer":"Lodge","activity":"Design","reference":"F1",
            "issue_date":"2020-03-03","due_date":"2020-03-31",
            "lines":[{"description":"Frame","net":"70","vat":"14"},{"description":"Base","net":"30","vat":"6"}],
            "net":"100","vat":"20","gross":"120"})
    }

    fn receipt(date: &str, net: &str, vat: &str, gross: &str) -> Value {
        json!({"collection_date":date,"issue_date":null,"vat_date":null,
            "customer":"Lodge","activity":"Design","reference":null,"origin":"Store","nature":"Sale",
            "payment_method":"Card","net":net,"vat":vat,"gross":gross})
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn invoices_count_only_collections_in_the_book(pool: PgPool) {
        let app = TestApp::new(pool);
        let created = app.create("/api/invoices", &invoice()).await;
        let uri = format!("/api/invoices/{}", created["id"]);
        let payments = format!("{uri}/payments");

        assert_eq!(created["issued"], invoice());
        assert_eq!(created["outstanding"], "120");
        assert_eq!(created["overdue"], true);
        assert_eq!(app.get("/api/receipts").await.1["page"]["total"], 0);

        let first = json!({"new":{"key":"P1","receipt":receipt("2020-04-04","33","7","40")}});
        let (status, partial) = app.json("POST", &payments, &first).await;

        assert_eq!(status, StatusCode::OK, "{partial}");
        assert_eq!(partial["outstanding"], "80");
        assert_eq!(app.json("POST", &payments, &first).await.1, partial);

        let note = json!({"reference":"C1","issue_date":"2020-04-06","net":"17","vat":"3","gross":"20"});
        let credits = format!("{uri}/credits");
        let (status, credited) = app.json("POST", &credits, &note).await;

        assert_eq!(status, StatusCode::OK, "{credited}");
        assert_eq!(credited["credit_notes"], json!([note]));
        assert_eq!(credited["outstanding"], "60");
        assert_eq!(
            app.json("POST", &credits, &note).await.0,
            StatusCode::UNPROCESSABLE_ENTITY
        );

        let changed = json!({"new":{"key":"P1","receipt":receipt("2020-04-04","5","1","6")}});

        assert_eq!(
            app.json("POST", &payments, &changed).await.0,
            StatusCode::UNPROCESSABLE_ENTITY
        );

        let last = json!({"new":{"key":"P2","receipt":receipt("2020-05-01","50","10","60")}});
        let (_, paid) = app.json("POST", &payments, &last).await;

        assert_eq!(paid["outstanding"], "0");
        assert_eq!(paid["overdue"], false);
        assert_eq!(paid["issued"], invoice());
        assert_eq!(app.json("POST", &payments, &last).await.1, paid);
        assert_eq!(app.get("/api/invoices").await.1, json!([paid]));

        let (_, book) = app.get("/api/receipts").await;
        let receipts = &book["page"]["records"];

        assert_eq!(book["page"]["total"], 2);
        assert_eq!(book["totals"]["gross"], "100");
        assert_eq!(receipts[0]["reference"], "F1");
        assert_eq!(receipts[0]["issue_date"], "2020-03-03");
        assert_eq!(receipts[0]["collection_date"], "2020-05-01");
        assert_eq!(receipts[1]["collection_date"], "2020-04-04");
        assert_eq!(paid["receipt_ids"], json!([receipts[1]["id"], receipts[0]["id"]]));
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn linking_a_historical_invoice_preserves_the_receipt_and_checks_later_corrections(pool: PgPool) {
        let app = TestApp::new(pool);
        let original = receipt("2020-04-04", "100", "20", "120");
        let entry = app.create("/api/receipts", &original).await;
        let book = app.get("/api/receipts").await;
        let created = app.create("/api/invoices", &invoice()).await;
        let uri = format!("/api/invoices/{}", created["id"]);
        let link = json!({"existing":{"receipt_id":entry["id"]}});
        let payments = format!("{uri}/payments");
        let (status, paid) = app.json("POST", &payments, &link).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(paid["outstanding"], "0");
        assert_eq!(app.json("POST", &payments, &link).await.1, paid);
        assert_eq!(app.get("/api/receipts").await, book);
        assert_eq!(app.get("/api/receipts?search=f1").await, book);
        app.assert_workbook("/api/receipts/export?search=f1", &[("E2", "F1"), ("G2", "2020-03-03")])
            .await;

        let mut other = invoice();

        other["reference"] = json!("F2");

        let second = app.create("/api/invoices", &other).await;
        let other_payments = format!("/api/invoices/{}/payments", second["id"]);

        assert_eq!(
            app.json("POST", &other_payments, &link).await.0,
            StatusCode::UNPROCESSABLE_ENTITY
        );

        let corrections = format!("/api/receipts/{}/corrections", entry["id"]);
        let mut wrong = original.clone();

        wrong["customer"] = json!("Orbit");

        let invalid = json!({"reason":"Customer","receipt":wrong});

        assert_eq!(
            app.json("POST", &corrections, &invalid).await.0,
            StatusCode::UNPROCESSABLE_ENTITY
        );
        assert_eq!(app.get("/api/receipts").await, book);

        let correction = json!({"reason":"Deposit","receipt":receipt("2020-04-04","50","10","60")});

        app.create(&corrections, &correction).await;

        assert_eq!(app.get(&uri).await.1["outstanding"], "60");
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn inconsistent_invoices_and_allocations_leave_no_book_entry(pool: PgPool) {
        let app = TestApp::new(pool);
        let mut invalid = invoice();

        invalid["lines"][0]["net"] = json!("69");

        assert_eq!(
            app.json("POST", "/api/invoices", &invalid).await.0,
            StatusCode::UNPROCESSABLE_ENTITY
        );

        let created = app.create("/api/invoices", &invoice()).await;
        let uri = format!("/api/invoices/{}", created["id"]);

        assert_eq!(
            app.json("POST", "/api/invoices", &invoice()).await.0,
            StatusCode::UNPROCESSABLE_ENTITY
        );

        for payment in [
            receipt("2020-04-04", "100", "21", "121"),
            receipt("2020-04-04", "101", "0", "101"),
        ] {
            let body = json!({"new":{"key":"P1","receipt":payment}});

            assert_eq!(
                app.json("POST", &format!("{uri}/payments"), &body).await.0,
                StatusCode::UNPROCESSABLE_ENTITY
            );
        }

        let note = json!({"reference":"C1","issue_date":"2020-04-06","net":"100","vat":"21","gross":"121"});

        assert_eq!(
            app.json("POST", &format!("{uri}/credits"), &note).await.0,
            StatusCode::UNPROCESSABLE_ENTITY
        );
        assert_eq!(app.get(&uri).await.1, created);
        assert_eq!(app.get("/api/receipts").await.1["page"]["total"], 0);
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn concurrent_payments_cannot_overdraw_an_invoice(pool: PgPool) {
        let app = TestApp::new(pool);
        let created = app.create("/api/invoices", &invoice()).await;
        let uri = format!("/api/invoices/{}/payments", created["id"]);
        let first = json!({"new":{"key":"P1","receipt":receipt("2020-04-04","60","12","72")}});
        let second = json!({"new":{"key":"P2","receipt":receipt("2020-04-05","60","12","72")}});
        let (a, b) = tokio::join!(app.json("POST", &uri, &first), app.json("POST", &uri, &second));
        let mut statuses = [a.0, b.0];

        statuses.sort();

        assert_eq!(statuses, [StatusCode::OK, StatusCode::UNPROCESSABLE_ENTITY]);
        assert_eq!(app.get("/api/receipts").await.1["page"]["total"], 1);
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn invoice_originals_remain_downloadable_after_replacement(pool: PgPool) {
        let app = TestApp::new(pool);
        let created = app.create("/api/invoices", &invoice()).await;
        let uri = format!("/api/invoices/{}", created["id"]);
        let originals = format!("{uri}/originals");

        assert_eq!(created["original_ids"], json!([]));
        assert_eq!(
            app.upload("POST", "/api/invoices/999/originals", "invoice.pdf", b"%PDF-1.7")
                .await
                .0,
            StatusCode::NOT_FOUND
        );

        let mut ids = Vec::new();

        for bytes in [b"%PDF-1.7 A", b"%PDF-1.7 B"] {
            let (status, file) = app.upload("POST", &originals, "invoice.pdf", bytes).await;

            assert_eq!(status, StatusCode::CREATED);
            ids.insert(0, file["id"].clone());
        }

        assert_eq!(
            app.upload("POST", &originals, "invalid.pdf", b"invalid").await.0,
            StatusCode::UNPROCESSABLE_ENTITY
        );
        assert_eq!(app.get(&uri).await.1["original_ids"], json!(ids));

        for (id, bytes) in ids.iter().zip([b"%PDF-1.7 B", b"%PDF-1.7 A"]) {
            let file = format!("/api/files/{id}");

            assert_eq!(app.delete(&file).await.0, StatusCode::CONFLICT);

            let request = Request::get(format!("{file}/content")).body(Body::empty()).unwrap();

            assert_eq!(app.send(request).await.2, bytes);
        }
    }
}
