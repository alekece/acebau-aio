//! Monthly returns, filings, settlements and their supporting documents.

use acebau_database::{
    Connection, Database, Record,
    models::{
        Declaration, DeclarationDetail, DeclarationId, DeclarationMonth, DocumentPurpose, File, Filing,
        FinancialDocument, Settlement,
    },
};
use axum::{extract::State, http::StatusCode};
use serde::Deserialize;
use utoipa::ToSchema;

use crate::{
    file::{FileLibrary, FileUpload},
    json::{Json, JsonFile},
    multipart::FileForm,
    path::Path,
    response::ErrorResponse,
};

type DeclarationRecord = Record<Declaration>;
type FileRecord = Record<File>;

#[derive(Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Proof {
    FilingReceipt,
    PaymentProof,
}

/// Lists prepared and filed returns, newest month first.
#[utoipa::path(
    get, path = "/api/declarations", tag = "declarations",
    responses(
        (status = OK, description = "Both returns for each open month", body = Vec<DeclarationRecord>),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn list_declarations(
    State(mut database): State<Database>,
) -> Result<Json<Vec<DeclarationRecord>>, ErrorResponse> {
    Ok(Json(database.repository::<Declaration>().fetch_all().await?))
}

/// Opens both returns for a month. Omit the period to open this year through today and past years with book entries, including empty months.
#[utoipa::path(
    post, path = "/api/declarations", tag = "declarations", request_body = DeclarationMonth,
    responses(
        (status = OK, description = "New and existing returns", body = Vec<DeclarationRecord>),
        (status = UNPROCESSABLE_ENTITY, description = "Invalid first day of the month", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn prepare_declarations(
    State(mut database): State<Database>,
    Json(month): Json<DeclarationMonth>,
) -> Result<Json<Vec<DeclarationRecord>>, ErrorResponse> {
    Ok(Json(database.repository::<Declaration>().prepare(month).await?))
}

/// Compares the filed lines with the current books.
#[utoipa::path(
    get, path = "/api/declarations/{id}", tag = "declarations",
    params(("id" = DeclarationId, Path, description = "The monthly return")),
    responses(
        (status = OK, description = "The return and supporting lines", body = DeclarationDetail),
        (status = NOT_FOUND, description = "Unknown return", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn get_declaration(
    State(mut database): State<Database>,
    Path(id): Path<DeclarationId>,
) -> Result<Json<DeclarationDetail>, ErrorResponse> {
    Ok(Json(database.repository::<Declaration>().detail(id).await?))
}

/// Records the filing and preserves the supporting lines.
#[utoipa::path(
    post, path = "/api/declarations/{id}/filing", tag = "declarations", request_body = Filing,
    params(("id" = DeclarationId, Path, description = "The monthly return")),
    responses(
        (status = CREATED, description = "The updated return", body = DeclarationRecord),
        (status = NOT_FOUND, description = "Unknown return", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "Malformed, early or duplicate filing, repeated field or Urssaf credit", body = ErrorResponse),
        (status = CONFLICT, description = "A concurrent change prevented confirmation", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn file_declaration(
    State(mut database): State<Database>,
    Path(id): Path<DeclarationId>,
    Json(body): Json<Filing>,
) -> Result<(StatusCode, Json<DeclarationRecord>), ErrorResponse> {
    let record = database.repository::<Declaration>().file(id, body).await?;

    Ok((StatusCode::CREATED, Json(record)))
}

/// Records a debit or VAT credit separately from filing.
#[utoipa::path(
    post, path = "/api/declarations/{id}/settlement", tag = "declarations", request_body = Settlement,
    params(("id" = DeclarationId, Path, description = "The monthly return")),
    responses(
        (status = CREATED, description = "The updated return", body = DeclarationRecord),
        (status = NOT_FOUND, description = "Unknown return", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "Malformed settlement, no corresponding open balance or date before filing", body = ErrorResponse),
        (status = CONFLICT, description = "A concurrent change prevented confirmation", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn settle_declaration(
    State(mut database): State<Database>,
    Path(id): Path<DeclarationId>,
    Json(body): Json<Settlement>,
) -> Result<(StatusCode, Json<DeclarationRecord>), ErrorResponse> {
    let record = database.repository::<Declaration>().settle(id, body).await?;

    Ok((StatusCode::CREATED, Json(record)))
}

/// Keeps a new proof and preserves earlier versions, before or after confirmation.
#[utoipa::path(
    post, path = "/api/declarations/{id}/proofs/{proof}", tag = "declarations",
    params(("id" = DeclarationId, Path, description = "The monthly return"), ("proof" = Proof, Path, description = "What the file proves")),
    request_body(content((FileForm = "multipart/form-data"), (JsonFile = "application/json"))),
    responses(
        (status = CREATED, description = "The current proof", body = FileRecord),
        (status = NOT_FOUND, description = "Unknown return or purpose", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "Invalid upload or file other than PDF, JPEG or PNG", body = ErrorResponse),
        (status = PAYLOAD_TOO_LARGE, description = "The upload exceeds the size limit", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database or storage cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn upload_proof(
    State(library): State<FileLibrary>,
    State(mut database): State<Database>,
    Path((id, proof)): Path<(DeclarationId, Proof)>,
    upload: FileUpload,
) -> Result<(StatusCode, Json<FileRecord>), ErrorResponse> {
    let file = library.receive(upload).await?;
    let document = FinancialDocument {
        purpose: match proof {
            Proof::FilingReceipt => DocumentPurpose::FilingReceipt,
            Proof::PaymentProof => DocumentPurpose::PaymentProof,
        },
        record_id: id.0,
    };

    let proof = library.create(&mut database, file, None, Some(document)).await?;

    Ok((StatusCode::CREATED, Json(proof)))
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

    async fn prepare(app: &TestApp, body: Value) -> Value {
        let (status, returns) = app.json("POST", "/api/declarations", &body).await;

        assert_eq!(status, StatusCode::OK, "{returns}");

        returns
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn declarations_open_active_years_without_filling_centuries_between_them(pool: PgPool) {
        let app = TestApp::new(pool);
        let receipt = json!({
            "collection_date":"1000-04-04","vat_date":"1000-05-01","customer":"Lodge",
            "origin":"Store","nature":"Goods","activity":"Orbit","payment_method":"Card",
            "net":"500","vat":"100","gross":"600"
        });

        app.create("/api/receipts", &receipt).await;

        let all = prepare(&app, json!({})).await;
        let returns = all.as_array().unwrap();

        assert!(returns.len() <= 48);
        assert_eq!(
            returns
                .iter()
                .filter(|row| row["period"].as_str().unwrap().starts_with("1000"))
                .count(),
            24
        );

        let april = prepare(&app, json!({"period":"1000-04-01"})).await;
        let may = prepare(&app, json!({"period":"1000-05-01"})).await;

        for (row, expected) in [(&april[0], 0), (&april[1], 1), (&may[0], 1), (&may[1], 0)] {
            let detail = app.get(&format!("/api/declarations/{}", row["id"])).await.1;

            assert_eq!(detail["current"]["receipts"].as_array().unwrap().len(), expected);
        }
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn declarations_keep_filed_lines_and_both_proofs_after_a_correction(pool: PgPool) {
        let app = TestApp::new(pool);
        let mut receipt = json!({
            "collection_date":"2020-04-04","vat_date":"2020-04-12","customer":"Lodge",
            "origin":"Store","nature":"Goods","activity":"Orbit","payment_method":"Card",
            "net":"500","vat":"100","gross":"600"
        });

        let entry = app.create("/api/receipts", &receipt).await;
        let all = prepare(&app, json!({})).await;
        let april = prepare(&app, json!({"period":"2020-04-01"})).await;

        assert!(
            all.as_array()
                .unwrap()
                .windows(2)
                .any(|pair| pair == april.as_array().unwrap())
        );
        assert_eq!(all, app.get("/api/declarations").await.1);
        assert_eq!(april[0]["authority"], "tva");
        assert_eq!(april[1]["authority"], "urssaf");
        assert_eq!(april[1]["status"], "preparing");

        let tva = format!("/api/declarations/{}", april[0]["id"]);
        let urssaf = format!("/api/declarations/{}", april[1]["id"]);
        let filing = json!({"filing_date":"2020-05-28","amount":"85","figures":[{"field":"Goods","amount":"500"}]});
        let payment = json!({"payment":"2020-06-02"});

        let (status, proof) = app
            .upload(
                "POST",
                &format!("{urssaf}/proofs/filing_receipt"),
                "receipt.pdf",
                b"%PDF-1.7 filing",
            )
            .await;

        assert_eq!(status, StatusCode::CREATED, "{proof}");
        assert_eq!(
            app.json("POST", &format!("{urssaf}/settlement"), &payment).await.0,
            StatusCode::UNPROCESSABLE_ENTITY
        );

        for invalid in [
            json!({"filing_date":"2020-03-31","amount":"85","figures":[]}),
            json!({"filing_date":"2020-05-28","amount":"85","figures":[filing["figures"][0],filing["figures"][0]]}),
        ] {
            assert_eq!(
                app.json("POST", &format!("{urssaf}/filing"), &invalid).await.0,
                StatusCode::UNPROCESSABLE_ENTITY
            );
        }

        let vat = app
            .create(
                &format!("{tva}/filing"),
                &json!({"filing_date":"2020-05-15","amount":"100","figures":[{"field":"08","amount":"500"}]}),
            )
            .await;

        let due = app.create(&format!("{urssaf}/filing"), &filing).await;

        assert_eq!(vat["filing_receipt_ids"], json!([]));
        assert_eq!(due["filing_receipt_ids"], json!([proof["id"]]));
        assert_eq!(due["status"], "payment_due");
        assert_eq!(due["payment_date"], Value::Null);
        assert_eq!(
            app.json("POST", &format!("{urssaf}/filing"), &filing).await.0,
            StatusCode::UNPROCESSABLE_ENTITY
        );

        let paid = app.create(&format!("{urssaf}/settlement"), &payment).await;

        assert_eq!(paid["status"], "paid");
        assert_eq!(paid["filing_date"], "2020-05-28");
        assert_eq!(paid["payment_date"], "2020-06-02");

        let (_, debit) = app
            .upload(
                "POST",
                &format!("{urssaf}/proofs/payment_proof"),
                "debit.pdf",
                b"%PDF-1.7 debit",
            )
            .await;

        let before = app.get(&urssaf).await.1;

        assert_eq!(before["sources_changed"], false);
        assert_eq!(before["filed"]["receipts"], json!([entry]));
        assert_eq!(before["declaration"]["amount"], "85");
        assert_eq!(before["declaration"]["figures"], filing["figures"]);

        receipt["net"] = json!("510");
        receipt["gross"] = json!("610");

        app.create(
            &format!("/api/receipts/{}/corrections", entry["id"]),
            &json!({"reason":"Balance","receipt":receipt}),
        )
        .await;

        let after = app.get(&urssaf).await.1;

        assert_eq!(after["sources_changed"], true);
        assert_eq!(after["filed"], before["filed"]);
        assert_eq!(after["declaration"], before["declaration"]);
        assert_eq!(after["current"]["receipts"][0]["net"], "510");
        assert_eq!(after["declaration"]["payment_proof_ids"], json!([debit["id"]]));
        assert_eq!(app.get(&tva).await.1["declaration"], vat);

        for (file, bytes) in [(proof, b"%PDF-1.7 filing".as_slice()), (debit, b"%PDF-1.7 debit")] {
            let request = Request::get(format!("/api/files/{}/content", file["id"]))
                .body(Body::empty())
                .unwrap();

            assert_eq!(app.send(request).await.2, bytes);
        }
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn declarations_keep_credits_and_zero_returns_out_of_payments(pool: PgPool) {
        let app = TestApp::new(pool);
        let month = json!({"period":"2020-03-01"});
        let pair = prepare(&app, month.clone()).await;
        let vat = format!("/api/declarations/{}", pair[0]["id"]);
        let urssaf = format!("/api/declarations/{}", pair[1]["id"]);
        let mut purchase = json!({
            "supplier":"Lodge", "reference":"F-7", "issue_date":"2019-12-10", "payment_date":"2019-12-18",
            "activity":null, "category":"Supplies", "payment_method":"Card",
            "net":"50", "vat":"10", "other_taxes":"0", "gross":"60",
            "professional_share":"1","supporting_note":null,
            "vat_status":"retained", "retained_vat":"10", "vat_box":"20", "original_month":"2019-12-01",
            "deduction_month":"2020-03-01","catch_up_reason":"Late evidence"
        });
        let mut filing = json!({"filing_date":"2020-04-05","amount":"-10","figures":[{"field":"20","amount":"10"}]});
        let entry = app.create("/api/purchases", &purchase).await;

        assert_eq!(
            app.json("POST", &format!("{urssaf}/filing"), &filing).await.0,
            StatusCode::UNPROCESSABLE_ENTITY
        );
        assert_eq!(
            app.create(&format!("{vat}/filing"), &filing).await["status"],
            "credit_pending"
        );

        purchase["deduction_month"] = json!("2020-04-01");

        app.create(
            &format!("/api/purchases/{}/corrections", entry["id"]),
            &json!({"reason":"Eligibility","purchase":purchase}),
        )
        .await;

        let detail = app.get(&vat).await.1;

        assert_eq!(detail["filed"]["purchases"][0]["payment"], entry["payment"]);
        assert_eq!(detail["current"]["purchases"], json!([]));
        assert_eq!(detail["sources_changed"], true);

        filing["amount"] = json!("0");
        filing["figures"] = json!([]);

        let zero = app.create(&format!("{urssaf}/filing"), &filing).await;

        assert_eq!(zero["status"], "zero_due");

        for path in [&vat, &urssaf] {
            assert_eq!(
                app.json("POST", &format!("{path}/settlement"), &json!({"payment":"2020-05-02"}))
                    .await
                    .0,
                StatusCode::UNPROCESSABLE_ENTITY
            );
        }

        let credit = app
            .create(&format!("{vat}/settlement"), &json!({"credit":"2020-05-11"}))
            .await;

        assert_eq!(credit["credit_date"], "2020-05-11");
        assert_eq!(credit["payment_date"], Value::Null);
        assert_eq!(credit["status"], "credit_received");
        assert_eq!(prepare(&app, month).await, json!([credit, zero]));
    }
}
