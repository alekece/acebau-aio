//! The purchases book and the history of each purchase.

use acebau_database::{
    Connection, Database, IsolationLevel, PageQuery, Record,
    models::{
        DocumentPurpose, File, FinancialDocument, PaidPurchase, Purchase, PurchaseAmounts, PurchaseBook,
        PurchaseCorrection, PurchaseEntry, PurchaseEstimate, PurchaseFilter, PurchaseId,
    },
    types::NonBlank,
};
use axum::{
    extract::{FromRef, FromRequest, Request, State},
    http::StatusCode,
};

use crate::{
    file::{FileLibrary, FileUpload},
    json::{Json, JsonFile},
    multipart::FileForm,
    path::Path,
    query::Query,
    response::ErrorResponse,
};

type PurchaseRecord = Record<Purchase>;
type FileRecord = Record<File>;

/// A supplier payment with an optional key reused only when retrying the same draft.
#[derive(serde::Deserialize, utoipa::ToSchema)]
pub struct PurchaseRegistration {
    #[serde(flatten)]
    purchase: PaidPurchase,
    key: Option<NonBlank>,
}

/// A supplier payment and its evidence. Include the purchase ID when completing
/// an existing payment, leaving its amount and date unchanged.
#[derive(serde::Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub struct PurchaseConfirmation {
    purchase_id: Option<PurchaseId>,
    key: Option<NonBlank>,
    purchase: PaidPurchase,
    file: JsonFile,
}

impl<S: Send + Sync> FromRequest<S> for PurchaseConfirmation
where
    FileLibrary: FromRef<S>,
{
    type Rejection = ErrorResponse;

    async fn from_request(request: Request, state: &S) -> Result<Self, ErrorResponse> {
        JsonFile::read(request, FileLibrary::from_ref(state).file_limit()).await
    }
}

/// Computes the total and the professional share of invoiced VAT without recording a purchase.
#[utoipa::path(
    post, path = "/api/purchases/amounts", tag = "purchases",
    request_body = PurchaseEstimate,
    responses(
        (status = OK, description = "Amounts in euros", body = PurchaseAmounts),
        (status = UNPROCESSABLE_ENTITY, description = "Invalid amount or share", body = ErrorResponse),
    ),
)]
pub async fn purchase_amounts(Json(breakdown): Json<PurchaseEstimate>) -> Result<Json<PurchaseAmounts>, ErrorResponse> {
    Ok(Json(breakdown.amounts()?))
}

/// Records a purchase or completes a previously recorded payment together with its proof.
#[utoipa::path(
    post, path = "/api/purchases/confirm", tag = "purchases",
    request_body = PurchaseConfirmation,
    responses(
        (status = CREATED, description = "The purchase with its new proof", body = PurchaseRecord),
        (status = NOT_FOUND, description = "Unknown purchase", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "Invalid purchase, inconsistent payment or unsupported file", body = ErrorResponse),
        (status = PAYLOAD_TOO_LARGE, description = "The upload exceeds the size limit", body = ErrorResponse),
        (status = CONFLICT, description = "Concurrent changes prevented the update", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database or storage cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn confirm_purchase(
    State(library): State<FileLibrary>,
    State(mut database): State<Database>,
    body: PurchaseConfirmation,
) -> Result<(StatusCode, Json<PurchaseRecord>), ErrorResponse> {
    let file = library.receive(FileUpload::Json(body.file)).await?;
    let mut transaction = database.begin_with(IsolationLevel::Serializable).await?;
    if let Some(record) = transaction
        .repository::<Purchase>()
        .confirmed(body.purchase_id, &body.purchase, &file.content.digest())
        .await?
    {
        transaction.commit().await?;
        return Ok((StatusCode::CREATED, Json(record)));
    }

    let record = match body.purchase_id {
        Some(id) => {
            transaction
                .repository::<Purchase>()
                .complete(id, &body.purchase)
                .await?
        }
        None => {
            transaction
                .repository::<Purchase>()
                .record(&body.purchase, body.key.as_ref())
                .await?
        }
    };
    let document = FinancialDocument {
        purpose: DocumentPurpose::PurchaseEvidence,
        record_id: record.id.0,
    };
    library.create(&mut transaction, file, None, Some(document)).await?;
    let record = transaction.repository::<Purchase>().fetch_by_id(record.id).await?;
    transaction.commit().await?;
    Ok((StatusCode::CREATED, Json(record)))
}

/// Removes a purchase from the register and releases its bank movement. Filed returns remain intact.
#[utoipa::path(
    delete, path = "/api/purchases/{purchase_id}", tag = "purchases",
    params(("purchase_id" = PurchaseId, Path, description = "The purchase identifier")),
    responses(
        (status = NO_CONTENT, description = "Purchase removed"),
        (status = NOT_FOUND, description = "Unknown purchase", body = ErrorResponse),
        (status = CONFLICT, description = "Concurrent changes prevented removal", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn delete_purchase(
    State(mut database): State<Database>,
    Path(id): Path<PurchaseId>,
) -> Result<StatusCode, ErrorResponse> {
    database.repository::<Purchase>().retire(id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Lists purchases by descending payment date with totals over the whole selection.
#[utoipa::path(
    get, path = "/api/purchases", tag = "purchases",
    params(PurchaseFilter, PageQuery),
    responses(
        (status = OK, description = "The selected purchases and their totals", body = PurchaseBook),
        (status = UNPROCESSABLE_ENTITY, description = "A query parameter is malformed or an offset comes without a limit", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn list_purchases(
    State(mut database): State<Database>,
    Query(filter): Query<PurchaseFilter>,
    Query(page): Query<PageQuery>,
) -> Result<Json<PurchaseBook>, ErrorResponse> {
    Ok(Json(database.repository::<Purchase>().book(filter, page).await?))
}

/// Records a supplier payment and its VAT review.
#[utoipa::path(
    post, path = "/api/purchases", tag = "purchases",
    request_body = PurchaseRegistration,
    responses(
        (status = CREATED, description = "The purchase", body = PurchaseRecord),
        (status = UNPROCESSABLE_ENTITY, description = "Malformed or duplicate supplier invoice, inconsistent amounts or invalid VAT review", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn create_purchase(
    State(mut database): State<Database>,
    Json(body): Json<PurchaseRegistration>,
) -> Result<(StatusCode, Json<PurchaseRecord>), ErrorResponse> {
    let record = database
        .repository::<Purchase>()
        .record(&body.purchase, body.key.as_ref())
        .await?;

    Ok((StatusCode::CREATED, Json(record)))
}

/// Reads the current values of a purchase.
#[utoipa::path(
    get, path = "/api/purchases/{purchase_id}", tag = "purchases",
    params(("purchase_id" = PurchaseId, Path, description = "The purchase's identifier")),
    responses(
        (status = OK, description = "The current purchase", body = PurchaseRecord),
        (status = NOT_FOUND, description = "No purchase has this identifier", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn get_purchase(
    State(mut database): State<Database>,
    Path(id): Path<PurchaseId>,
) -> Result<Json<PurchaseRecord>, ErrorResponse> {
    Ok(Json(database.repository::<Purchase>().fetch_by_id(id).await?))
}

/// Reads the original purchase followed by each correction in recording order.
#[utoipa::path(
    get, path = "/api/purchases/{purchase_id}/history", tag = "purchases",
    params(("purchase_id" = PurchaseId, Path, description = "The purchase's identifier")),
    responses(
        (status = OK, description = "The original and all corrections", body = Vec<PurchaseEntry>),
        (status = NOT_FOUND, description = "No purchase has this identifier", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn purchase_history(
    State(mut database): State<Database>,
    Path(id): Path<PurchaseId>,
) -> Result<Json<Vec<PurchaseEntry>>, ErrorResponse> {
    Ok(Json(database.repository::<Purchase>().history(id).await?))
}

/// Records a dated correction with all replacement values and a reason.
#[utoipa::path(
    post, path = "/api/purchases/{purchase_id}/corrections", tag = "purchases",
    params(("purchase_id" = PurchaseId, Path, description = "The purchase's identifier")),
    request_body = PurchaseCorrection,
    responses(
        (status = CREATED, description = "The corrected purchase", body = PurchaseRecord),
        (status = NOT_FOUND, description = "No purchase has this identifier", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "Malformed or duplicate supplier invoice, blank reason, inconsistent amounts, invalid VAT review or conflict with a bank movement", body = ErrorResponse),
        (status = CONFLICT, description = "Concurrent changes prevented the correction", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn correct_purchase(
    State(mut database): State<Database>,
    Path(id): Path<PurchaseId>,
    Json(correction): Json<PurchaseCorrection>,
) -> Result<(StatusCode, Json<PurchaseRecord>), ErrorResponse> {
    let record = database.repository::<Purchase>().correct(id, &correction).await?;

    Ok((StatusCode::CREATED, Json(record)))
}

/// Retains purchase evidence or replacement. Earlier versions remain downloadable.
#[utoipa::path(
    post, path = "/api/purchases/{purchase_id}/evidence", tag = "purchases",
    params(("purchase_id" = PurchaseId, Path, description = "The purchase identifier")),
    request_body(content((FileForm = "multipart/form-data"), (JsonFile = "application/json"))),
    responses(
        (status = CREATED, description = "The new current file", body = FileRecord),
        (status = NOT_FOUND, description = "Unknown purchase", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "Invalid upload or file other than PDF, JPEG or PNG", body = ErrorResponse),
        (status = PAYLOAD_TOO_LARGE, description = "The upload exceeds the size limit", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database or storage cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn upload_evidence(
    State(file_library): State<FileLibrary>,
    State(mut database): State<Database>,
    Path(id): Path<PurchaseId>,
    upload: FileUpload,
) -> Result<(StatusCode, Json<FileRecord>), ErrorResponse> {
    let file = file_library.receive(upload).await?;

    let document = FinancialDocument {
        purpose: DocumentPurpose::PurchaseEvidence,
        record_id: id.0,
    };

    let original = file_library.create(&mut database, file, None, Some(document)).await?;

    Ok((StatusCode::CREATED, Json(original)))
}

#[cfg(test)]
mod tests {
    use std::{
        fs::{read, read_dir, remove_dir_all, remove_file},
        io::Read,
    };

    use axum::{
        body::Body,
        http::{Request, StatusCode, header},
    };
    use serde_json::{Value, from_reader, json};
    use sqlx::PgPool;

    use crate::testing::TestApp;

    fn purchase() -> Value {
        json!({
            "supplier":"Lodge", "reference":"F-7", "issue_date":"2025-12-10", "payment_date":"2025-12-18",
            "activity":null, "category":"Supplies", "payment_method":"Card",
            "net":"49", "vat":"10", "other_taxes":"1", "gross":"60",
            "professional_share":"0.5","supporting_note":"Shared workshop",
            "vat_status":"retained", "retained_vat":"5", "vat_box":"20", "original_month":"2025-12-01",
            "deduction_month":"2026-04-01","catch_up_reason":"Late evidence"
        })
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn purchase_amounts_preview_respects_the_professional_share_without_recording_a_purchase(pool: PgPool) {
        let app = TestApp::new(pool);
        let mut input = json!({"net":"80","vat":"16","professional_share":"0.5","other_taxes":"0"});
        let (status, values) = app.json("POST", "/api/purchases/amounts", &input).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(values, json!({"gross":"96","vat":"16","professional_vat":"8"}));
        let mut paid = json!({"net":"80","gross":"96","professional_share":"0.5"});
        assert_eq!(app.json("POST", "/api/purchases/amounts", &paid).await.1, values);
        paid["net"] = json!("97");
        assert_eq!(
            app.json("POST", "/api/purchases/amounts", &paid).await.0,
            StatusCode::UNPROCESSABLE_ENTITY
        );
        input["professional_share"] = json!("1.1");
        assert_eq!(
            app.json("POST", "/api/purchases/amounts", &input).await.0,
            StatusCode::UNPROCESSABLE_ENTITY
        );
        assert_eq!(app.get("/api/purchases").await.1["page"]["total"], 0);
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn two_identical_payments_need_two_drafts_even_without_an_invoice(pool: PgPool) {
        let app = TestApp::new(pool);
        let mut draft = json!({
            "key":"first", "supplier":"Paper Studio", "payment_date":"2025-04-04",
            "payment_method":"Card", "gross":"96", "other_taxes":"0", "professional_share":"1",
            "vat_status":"pending", "retained_vat":"0"
        });
        let first = app.create("/api/purchases", &draft).await;
        assert_eq!(app.create("/api/purchases", &draft).await, first);
        draft["gross"] = json!("120");
        assert_eq!(
            app.json("POST", "/api/purchases", &draft).await.0,
            StatusCode::UNPROCESSABLE_ENTITY
        );
        draft["gross"] = json!("96");
        draft["key"] = json!("second");
        let second = app.create("/api/purchases", &draft).await;
        assert_ne!(first["id"], second["id"]);
        let (_, book) = app.get("/api/purchases").await;
        assert_eq!(book["page"]["total"], 2);
        assert_eq!(book["totals"]["gross"], "192");
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn purchase_without_breakdown_is_completed_on_the_same_payment_and_claimed_only_at_filing(pool: PgPool) {
        let app = TestApp::new(pool);
        app.set_business_dates(json!({"business_start":"2025-03-01","vat_liability":{"from":"2025-03-01"}}))
            .await;
        let mut payment = json!({
            "supplier":"Paper Studio", "payment_date":"2025-04-04", "payment_method":"Card",
            "gross":"96", "other_taxes":"0", "professional_share":"1",
            "vat_status":"pending", "retained_vat":"0"
        });
        let created = app.create("/api/purchases", &payment).await;
        let uri = format!("/api/purchases/{}", created["id"]);
        let (_, book) = app.get("/api/purchases?missing_evidence=true").await;
        assert_eq!(book["page"]["records"], json!([created]));
        assert_eq!(book["totals"]["gross"], "96");
        assert!(book["totals"]["net"].is_null());
        assert!(book["totals"]["vat"].is_null());
        assert!(created["payment"]["net"].is_null());
        assert!(created["payment"]["vat"].is_null());
        assert!(created["claimed_month"].is_null());

        let (_, returns) = app
            .json("POST", "/api/declarations", &json!({"period":"2025-04-01"}))
            .await;
        let april = format!("/api/declarations/{}", returns["declarations"][0]["id"]);
        let deductions = format!("{april}/purchases");
        assert_eq!(app.get(&deductions).await.1["deductible_vat"], "0");

        payment["net"] = json!("80");
        assert_eq!(
            app.json("POST", "/api/purchases", &payment).await.0,
            StatusCode::UNPROCESSABLE_ENTITY
        );
        payment["vat"] = json!("16");
        payment["vat_status"] = json!("retained");
        payment["retained_vat"] = json!("16");
        payment["vat_box"] = json!("20");
        let mut confirmation = json!({
            "purchase_id":created["id"], "purchase":payment, "file":{"name":"bill.pdf","content":"YmFk"}
        });
        assert_eq!(
            app.json("POST", "/api/purchases/confirm", &confirmation).await.0,
            StatusCode::UNPROCESSABLE_ENTITY
        );
        assert_eq!(app.get(&uri).await.1, created);
        confirmation["file"]["content"] = json!("JVBERi0xLjc=");
        confirmation["purchase"]["gross"] = json!("97");
        confirmation["purchase"]["net"] = json!("81");
        assert_eq!(
            app.json("POST", "/api/purchases/confirm", &confirmation).await.0,
            StatusCode::UNPROCESSABLE_ENTITY
        );
        assert_eq!(app.get(&uri).await.1, created);
        confirmation["purchase"]["gross"] = json!("96");
        confirmation["purchase"]["net"] = json!("80");
        let confirmed = app.create("/api/purchases/confirm", &confirmation).await;
        assert_eq!(confirmed["id"], created["id"]);
        assert_eq!(app.create("/api/purchases/confirm", &confirmation).await, confirmed);
        assert_eq!(confirmed["payment"]["payment_date"], "2025-04-04");
        assert_eq!(confirmed["evidence_ids"].as_array().unwrap().len(), 1);
        assert!(confirmed["claimed_month"].is_null());
        assert_eq!(app.get("/api/purchases").await.1["page"]["total"], 1);
        assert_eq!(app.get(&deductions).await.1["deductible_vat"], "16");
        app.file_return(
            &april,
            &json!({"filing_date":"2025-05-20","amount":"-16","figures":[{"field":"20","amount":"16"}]}),
        )
        .await;
        assert_eq!(app.get(&uri).await.1["claimed_month"], "2025-04-01");
        confirmation["purchase_id"] = Value::Null;
        confirmation["purchase"]["supplier"] = json!("Studio Nord");
        assert_eq!(
            app.json("POST", "/api/purchases/confirm", &confirmation).await.0,
            StatusCode::UNPROCESSABLE_ENTITY
        );
        confirmation["file"]["content"] = json!("JVBERi0xLjY=");
        let late = app.create("/api/purchases/confirm", &confirmation).await;
        confirmation["file"]["name"] = json!("renamed.pdf");
        assert_eq!(app.create("/api/purchases/confirm", &confirmation).await, late);
        assert_eq!(app.get("/api/purchases").await.1["page"]["total"], 2);
        assert_eq!(late["payment"]["original_month"], "2025-04-01");
        assert_eq!(late["payment"]["deduction_month"], "2025-05-01");
        assert!(late["claimed_month"].is_null());
        assert_eq!(app.delete(&uri).await.0, StatusCode::NO_CONTENT);
        assert_eq!(app.get(&uri).await.0, StatusCode::NOT_FOUND);
        assert_eq!(app.get(&april).await.1["filed"]["purchases"][0]["id"], created["id"]);
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn selected_evidence_includes_only_requested_purchases_matching_the_filters(pool: PgPool) {
        let app = TestApp::new(pool);
        let december_payment = app.create("/api/purchases", &purchase()).await;
        let proof_path = format!("/api/purchases/{}/evidence", december_payment["id"]);

        assert_eq!(
            app.upload("POST", &proof_path, "old.pdf", b"%PDF-1.7 old").await.0,
            StatusCode::CREATED
        );

        let (status, current) = app.upload("POST", &proof_path, "current.pdf", b"%PDF-1.7 new").await;

        assert_eq!(status, StatusCode::CREATED);

        let mut purchase = purchase();

        purchase["payment_date"] = json!("2026-04-04");
        purchase["reference"] = json!("April missing");
        let missing = app.create("/api/purchases", &purchase).await;

        purchase["reference"] = json!("April unchecked");
        let unchecked = app.create("/api/purchases", &purchase).await;

        let unchecked_path = format!("/api/purchases/{}/evidence", unchecked["id"]);

        let (status, unchecked_file) = app
            .upload("POST", &unchecked_path, "unchecked.pdf", b"%PDF-1.7 unchecked")
            .await;

        assert_eq!(status, StatusCode::CREATED);

        purchase["reference"] = json!("May");
        purchase["deduction_month"] = json!("2026-05-01");
        let may = app.create("/api/purchases", &purchase).await;

        let may_path = format!("/api/purchases/{}/evidence", may["id"]);

        assert_eq!(
            app.upload("POST", &may_path, "may.pdf", b"%PDF-1.7 May").await.0,
            StatusCode::CREATED
        );

        let path = "/api/purchases/evidence?deduction_month=2026-04-01&search=lodge&limit=1";

        let selection =
            json!({"purchase_ids":[december_payment["id"], missing["id"], may["id"], i64::MAX, missing["id"]]});

        let subset = || {
            Request::post(path)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(selection.to_string()))
                .unwrap()
        };

        let filename = format!("{}-{}.pdf", december_payment["id"], current["id"]);
        let mut purchases = vec![
            json!({"purchase_id":missing["id"], "reference":"April missing", "file":null}),
            json!({"purchase_id":december_payment["id"], "reference":"F-7", "file":filename}),
        ];

        let mut archive = app.download_archive(subset(), "application/zip").await;
        let manifest: Value = from_reader(archive.by_name("manifest.json").unwrap()).unwrap();
        let mut content = Vec::new();

        archive.by_name(&filename).unwrap().read_to_end(&mut content).unwrap();
        assert_eq!(content, b"%PDF-1.7 new");
        assert_eq!(archive.len(), 2);
        assert_eq!(manifest, json!({"missing":1, "purchases":purchases}));

        let unchecked_filename = format!("{}-{}.pdf", unchecked["id"], unchecked_file["id"]);

        purchases.insert(
            0,
            json!({"purchase_id":unchecked["id"], "reference":"April unchecked", "file":unchecked_filename}),
        );

        let mut archive = app.archive(path, "application/zip").await;
        let manifest: Value = from_reader(archive.by_name("manifest.json").unwrap()).unwrap();

        assert_eq!(archive.len(), 3);
        assert!(archive.by_name(&filename).is_ok());
        assert!(archive.by_name(&unchecked_filename).is_ok());
        assert_eq!(manifest, json!({"missing":1, "purchases":purchases}));

        let request = Request::post("/api/purchases/evidence?deduction_month=2026-04-01&search=wrong")
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(selection.to_string()))
            .unwrap();

        let mut archive = app.download_archive(request, "application/zip").await;
        let manifest: Value = from_reader(archive.by_name("manifest.json").unwrap()).unwrap();

        assert_eq!(manifest, json!({"missing":0, "purchases":[]}));

        remove_dir_all(app.storage_dir()).unwrap();
        let (status, _, error) = app.send_json(subset()).await;

        assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(error["code"], "unavailable");
    }

    #[tokio::test]
    async fn selected_evidence_requires_a_nonempty_list_of_purchase_ids() {
        let app = TestApp::without_database();

        for selection in [json!({"purchase_ids":[]}), json!({}), json!({"purchase_ids":["1"]})] {
            let (status, error) = app.json("POST", "/api/purchases/evidence", &selection).await;

            assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
            assert_eq!(error["code"], "invalid_input");
        }
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn missing_current_proof_does_not_restore_an_old_one_or_hide_a_storage_outage(pool: PgPool) {
        let app = TestApp::new(pool);
        let created = app.create("/api/purchases", &purchase()).await;
        let path = format!("/api/purchases/{}/evidence", created["id"]);

        for content in [b"%PDF-1.7 old", b"%PDF-1.7 new"] {
            assert_eq!(
                app.upload("POST", &path, "proof.pdf", content).await.0,
                StatusCode::CREATED
            );
        }

        for entry in read_dir(app.storage_dir()).unwrap() {
            let file = entry.unwrap().path();

            if read(&file).unwrap() == b"%PDF-1.7 new" {
                remove_file(file).unwrap();
            }
        }

        let mut archive = app.archive("/api/purchases/evidence", "application/zip").await;
        let manifest: Value = from_reader(archive.by_name("manifest.json").unwrap()).unwrap();

        assert_eq!(archive.len(), 1);
        assert_eq!(
            manifest,
            json!({"missing":1, "purchases":[{"purchase_id":created["id"], "reference":"F-7", "file":null}]})
        );

        assert_eq!(read_dir(app.storage_dir()).unwrap().count(), 1);
        remove_dir_all(app.storage_dir()).unwrap();

        assert_eq!(
            app.get("/api/purchases/evidence").await.0,
            StatusCode::SERVICE_UNAVAILABLE
        );
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn purchase_filters_apply_to_the_whole_selection_before_paging(pool: PgPool) {
        let app = TestApp::new(pool);

        for reference in ["A%_1", "A%_2", "ABC3", "A%_4"] {
            let mut payment = purchase();

            payment["reference"] = json!(reference);

            let created = app.create("/api/purchases", &payment).await;

            if reference == "A%_4" {
                let path = format!("/api/purchases/{}/evidence", created["id"]);

                assert_eq!(
                    app.upload("POST", &path, "proof.pdf", b"%PDF-1.7").await.0,
                    StatusCode::CREATED
                );
            }
        }

        let (_, book) = app
            .get("/api/purchases?search=a%25_&missing_evidence=true&vat_status=retained&deduction_month=2026-04-01&limit=1&offset=1")
            .await;

        assert_eq!(book["page"]["records"].as_array().unwrap().len(), 1);
        assert_eq!(book["page"]["total"], 2);
        assert_eq!(book["totals"]["gross"], "120");
        assert_eq!(book["totals"]["retained_vat"], "10");

        let (_, attached) = app.get("/api/purchases?search=ODg&missing_evidence=false").await;

        assert_eq!(attached["page"]["total"], 1);
        assert_eq!(attached["page"]["records"][0]["payment"]["reference"], "A%_4");
        assert_eq!(app.get("/api/purchases?vat_status=pending").await.1["page"]["total"], 0);
        assert_eq!(
            app.get("/api/purchases?search=%00").await.0,
            StatusCode::UNPROCESSABLE_ENTITY
        );
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn purchases_count_spending_and_deductions_in_separate_months(pool: PgPool) {
        let app = TestApp::new(pool);
        let mut pending = purchase();

        pending["vat_status"] = json!("pending");
        pending["retained_vat"] = json!("0");
        pending["vat_box"] = Value::Null;
        pending["deduction_month"] = Value::Null;
        pending["catch_up_reason"] = Value::Null;

        let created = app.create("/api/purchases", &pending).await;
        let uri = format!("/api/purchases/{}", created["id"]);
        let evidence = format!("{uri}/evidence");

        assert_eq!(created["evidence_ids"], json!([]));
        assert_eq!(
            app.upload("POST", "/api/purchases/999/evidence", "proof.pdf", b"%PDF-1.7")
                .await
                .0,
            StatusCode::NOT_FOUND
        );

        let (status, proof) = app.upload("POST", &evidence, "proof.pdf", b"%PDF-1.7 old").await;

        assert_eq!(status, StatusCode::CREATED);

        let corrected = app
            .create(
                &format!("{uri}/corrections"),
                &json!({"reason":"Proof received","purchase":purchase()}),
            )
            .await;

        assert_eq!(corrected["id"], created["id"]);
        assert_eq!(corrected["evidence_ids"], json!([proof["id"]]));

        let (_, replacement) = app.upload("POST", &evidence, "proof.pdf", b"%PDF-1.7 new").await;

        let (_, history) = app.get(&format!("{uri}/history")).await;

        assert_eq!(history[0]["evidence_id"], proof["id"]);
        assert_eq!(history[1]["evidence_id"], replacement["id"]);
        assert_eq!(history[0]["purchase"], pending);
        assert_eq!(history[1]["purchase"], purchase());
        assert_eq!(history[1]["reason"], "Proof received");
        assert!(history[1]["recorded_on"].is_string());

        assert_eq!(
            app.upload("POST", &evidence, "bad.pdf", b"bad").await.0,
            StatusCode::UNPROCESSABLE_ENTITY
        );

        let (_, december) = app
            .get("/api/purchases?from=2025-12-01&to=2025-12-31&shared=true")
            .await;

        assert_eq!(december["page"]["total"], 1);
        assert_eq!(
            december["totals"],
            json!({"net":"49","vat":"10","other_taxes":"1","gross":"60","retained_vat":"5"})
        );
        assert_eq!(app.get("/api/purchases?from=2026-04-01").await.1["page"]["total"], 0);
        assert_eq!(app.get("/api/purchases?shared=false").await.1["page"]["total"], 0);

        let (_, april) = app.get("/api/purchases?deduction_month=2026-04-01").await;
        let record = &april["page"]["records"][0];

        assert_eq!(april["totals"]["retained_vat"], "5");
        assert_eq!(record["payment"], purchase());
        assert_eq!(record["evidence_ids"], json!([replacement["id"], proof["id"]]));
        assert_eq!(
            app.get("/api/purchases?deduction_month=2025-12-01").await.1["page"]["total"],
            0
        );

        let mut other = purchase();

        other["reference"] = json!("=1+1");
        other["activity"] = json!("Commune");

        let missing = app.create("/api/purchases", &other).await;

        other["reference"] = json!("May");
        other["deduction_month"] = json!("2026-05-01");
        app.create("/api/purchases", &other).await;

        let (_, page) = app.get("/api/purchases?deduction_month=2026-04-01&limit=1").await;

        assert_eq!(page["page"]["next"], 1);
        app.assert_workbook(
            "/api/purchases/export?deduction_month=2026-04-01&limit=1",
            &[
                ("E2", "=1+1"),
                ("J1", "Activity (blank if shared)"),
                ("J2", "Commune"),
                ("A3", "1"),
                ("B3", "2"),
                ("D3", "Proof received"),
                ("E3", "F-7"),
                ("F3", "2025-12-18"),
                ("N3", "Retained"),
                ("Q3", "2026-04-01"),
                ("S4", "98"),
                ("T4", "20"),
                ("U4", "2"),
                ("V4", "120"),
                ("W4", "10"),
            ],
        )
        .await;

        app.assert_workbook(
            "/api/purchases/export?deduction_month=2026-04-01&language=fr",
            &[
                ("J1", "Activité (vide si commune)"),
                ("D3", "Proof received"),
                ("N3", "Retenue"),
                ("W4", "10"),
            ],
        )
        .await;

        let mut archive = app
            .archive(
                "/api/purchases/evidence?deduction_month=2026-04-01&limit=1",
                "application/zip",
            )
            .await;

        let manifest: Value = from_reader(archive.by_name("manifest.json").unwrap()).unwrap();
        let name = format!("{}-{}.pdf", created["id"], replacement["id"]);
        let mut current = Vec::new();

        archive.by_name(&name).unwrap().read_to_end(&mut current).unwrap();
        assert_eq!(current, b"%PDF-1.7 new");
        assert_eq!(archive.len(), 2);
        assert_eq!(
            manifest,
            json!({"missing":1,"purchases":[
                {"purchase_id":missing["id"],"reference":"=1+1","file":null},
                {"purchase_id":created["id"],"reference":"F-7","file":name}
            ]})
        );
        assert_eq!(app.get(&format!("{uri}/history")).await.1, history);

        for (file, bytes) in [(proof, b"%PDF-1.7 old"), (replacement, b"%PDF-1.7 new")] {
            let path = format!("/api/files/{}", file["id"]);

            assert_eq!(app.delete(&path).await.0, StatusCode::CONFLICT);

            let request = Request::get(format!("{path}/content")).body(Body::empty()).unwrap();

            assert_eq!(app.send(request).await.2, bytes);
        }
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn purchases_reject_inconsistent_amounts_and_reviews(pool: PgPool) {
        let app = TestApp::new(pool);

        for (field, value) in [
            ("gross", json!("59")),
            ("professional_share", json!("1.01")),
            ("retained_vat", json!("5.01")),
            ("vat_status", json!("excluded")),
            ("vat_box", Value::Null),
            ("original_month", Value::Null),
            ("deduction_month", json!("2025-11-01")),
            ("deduction_month", json!("2026-04-02")),
            ("catch_up_reason", Value::Null),
        ] {
            let mut invalid = purchase();

            invalid[field] = value;

            assert_eq!(
                app.json("POST", "/api/purchases", &invalid).await.0,
                StatusCode::UNPROCESSABLE_ENTITY,
                "{field}"
            );
        }

        app.create("/api/purchases", &purchase()).await;
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn purchases_keep_supplier_references_unique_through_corrections(pool: PgPool) {
        let app = TestApp::new(pool);
        let mut other = purchase();

        app.create("/api/purchases", &other).await;
        other["supplier"] = json!(" lodge ");

        assert_eq!(
            app.json("POST", "/api/purchases", &other).await.0,
            StatusCode::UNPROCESSABLE_ENTITY
        );

        other["supplier"] = json!("Orbit");

        let second = app.create("/api/purchases", &other).await;
        let uri = format!("/api/purchases/{}", second["id"]);
        let duplicate = json!({"reason":"Supplier","purchase":purchase()});

        assert_eq!(
            app.json("POST", &format!("{uri}/corrections"), &duplicate).await.0,
            StatusCode::UNPROCESSABLE_ENTITY
        );
        assert_eq!(app.get(&uri).await.1, second);
        assert_eq!(app.get(&format!("{uri}/history")).await.1.as_array().unwrap().len(), 1);
    }
}
