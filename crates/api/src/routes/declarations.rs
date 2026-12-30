//! Monthly returns, filings, settlements and their supporting documents.

use acebau_database::{
    Connection, Database, Record,
    models::{
        Authority, Ca3, Ca3Purchases, Ca3Sales, Ca3Selection, Declaration, DeclarationDetail, DeclarationId,
        DeclarationMonth, DocumentPurpose, File, Filing, FinancialDocument, PreparedDeclarations, Settlement,
    },
};
use acebau_financial::filing::FilingPreview;
use axum::{extract::State, http::StatusCode};
use serde::Deserialize;
use tokio::io::AsyncReadExt;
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
        (status = OK, description = "All prepared and filed returns", body = Vec<DeclarationRecord>),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn list_declarations(
    State(mut database): State<Database>,
) -> Result<Json<Vec<DeclarationRecord>>, ErrorResponse> {
    Ok(Json(database.repository::<Declaration>().fetch_all().await?))
}

/// Prepares applicable returns for one month, including months without activity.
/// Omit the period to prepare the current month and list all retained returns.
/// An explicit period lists only that month's returns.
#[utoipa::path(
    post, path = "/api/declarations", tag = "declarations", request_body = DeclarationMonth,
    responses(
        (status = OK, description = "Returns and any unknown settings affecting preparation", body = PreparedDeclarations),
        (status = CONFLICT, description = "A concurrent change prevented preparation", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "Expected the first day of the current or a past month", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn prepare_declarations(
    State(mut database): State<Database>,
    Json(month): Json<DeclarationMonth>,
) -> Result<Json<PreparedDeclarations>, ErrorResponse> {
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

/// Prepares the monthly CA3 alongside any filed calculation.
#[utoipa::path(
    get, path = "/api/declarations/{id}/ca3", tag = "declarations",
    params(("id" = DeclarationId, Path, description = "The monthly TVA return")),
    responses(
        (status = OK, description = "Copyable fields, estimates, reviews and filing history", body = Ca3),
        (status = NOT_FOUND, description = "Unknown return or another authority", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn get_declaration_ca3(
    State(mut database): State<Database>,
    Path(id): Path<DeclarationId>,
) -> Result<Json<Ca3>, ErrorResponse> {
    Ok(Json(database.repository::<Declaration>().ca3(id).await?))
}

/// Prepares the current CA3 sales fields and sales still to check.
#[utoipa::path(
    get, path = "/api/declarations/{id}/sales", tag = "declarations",
    params(("id" = DeclarationId, Path, description = "The monthly TVA return")),
    responses(
        (status = OK, description = "Sales fields, VAT due and unresolved sales", body = Ca3Sales),
        (status = NOT_FOUND, description = "Unknown return or another authority", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn get_declaration_sales(
    State(mut database): State<Database>,
    Path(id): Path<DeclarationId>,
) -> Result<Json<Ca3Sales>, ErrorResponse> {
    Ok(Json(database.repository::<Declaration>().sales(id).await?))
}

/// Prepares the current CA3 deductions and purchases still to check.
#[utoipa::path(
    get, path = "/api/declarations/{id}/purchases", tag = "declarations",
    params(("id" = DeclarationId, Path, description = "The monthly TVA return")),
    responses(
        (status = OK, description = "Purchase fields, deductible VAT and unresolved purchases", body = Ca3Purchases),
        (status = NOT_FOUND, description = "Unknown return or another authority", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn get_declaration_purchases(
    State(mut database): State<Database>,
    Path(id): Path<DeclarationId>,
) -> Result<Json<Ca3Purchases>, ErrorResponse> {
    Ok(Json(database.repository::<Declaration>().purchases(id).await?))
}

/// Excludes or restores purchases on one draft CA3, leaving other returns and the register untouched.
#[utoipa::path(
    patch, path = "/api/declarations/{id}/purchases", tag = "declarations", request_body = Ca3Selection,
    params(("id" = DeclarationId, Path, description = "The monthly TVA return")),
    responses(
        (status = NO_CONTENT, description = "The selection has been applied"),
        (status = NOT_FOUND, description = "Unknown return or another authority", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "Already filed or invalid purchase selection", body = ErrorResponse),
        (status = CONFLICT, description = "A concurrent change prevented selection", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn select_declaration_purchases(
    State(mut database): State<Database>,
    Path(id): Path<DeclarationId>,
    Json(selection): Json<Ca3Selection>,
) -> Result<StatusCode, ErrorResponse> {
    database
        .repository::<Declaration>()
        .select_purchases(id, selection)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Records the filing and preserves the supporting lines.
#[utoipa::path(
    post, path = "/api/declarations/{id}/filing", tag = "declarations", request_body = Filing,
    params(("id" = DeclarationId, Path, description = "The monthly return")),
    responses(
        (status = CREATED, description = "The updated return", body = DeclarationRecord),
        (status = NOT_FOUND, description = "Unknown return", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "Missing filing receipt, malformed, early or duplicate filing, repeated field, Urssaf credit or invalid charges", body = ErrorResponse),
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

/// Only a matching receipt can prefill the return. Other uploads remain available for review.
#[derive(serde::Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ReceiptPreview {
    Recognized(FilingPreview),
    Mismatch,
    Unsupported,
}

/// Reads the latest filing receipt without filing the return or recording a payment.
#[utoipa::path(
    get, path = "/api/declarations/{id}/filing-preview", tag = "declarations",
    params(("id" = DeclarationId, Path, description = "The monthly return")),
    responses(
        (status = OK, description = "Suggested figures or the reason they are unavailable", body = ReceiptPreview),
        (status = NOT_FOUND, description = "Unknown return or missing receipt", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database or storage cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn preview_filing(
    State(mut library): State<FileLibrary>,
    State(mut database): State<Database>,
    Path(id): Path<DeclarationId>,
) -> Result<Json<ReceiptPreview>, ErrorResponse> {
    let row = database.repository::<Declaration>().fetch_by_id(id).await?;
    let file = row.filing_receipt_ids.first().ok_or_else(ErrorResponse::not_found)?;
    let (_, content) = library.read(*file).await?;
    let mut bytes = Vec::new();
    content
        .take(16 * 1024 * 1024 + 1)
        .read_to_end(&mut bytes)
        .await
        .map_err(|_| ErrorResponse::unavailable())?;
    let preview = tokio::task::spawn_blocking(move || FilingPreview::parse(&bytes))
        .await
        .map_err(|_| ErrorResponse::unavailable())?;
    Ok(Json(match preview {
        None => ReceiptPreview::Unsupported,
        Some(data) if data.period != row.period || data.is_ca3() != (row.authority == Authority::Tva) => {
            ReceiptPreview::Mismatch
        }
        Some(data) => ReceiptPreview::Recognized(data),
    }))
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
mod ca3;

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
    async fn declarations_group_urssaf_by_collection_month_and_fiscal_category(pool: PgPool) {
        let app = TestApp::new(pool);
        let settings = json!({
            "business_start":"2025-03-04","vat_liability":{"from":"2025-04-01"},
            "activities":[
                {"activity":"Clocks","category":"bic_goods"},
                {"activity":"Lamps","category":"bic_goods"},
                {"activity":"Design","category":"bnc_services"}
            ]
        });

        assert_eq!(
            app.json("PATCH", "/api/settings/business", &settings).await.0,
            StatusCode::OK
        );

        let mut receipt = json!({
            "issue_date":"2025-03-03","collection_date":"2025-04-04","vat_date":"2025-05-01",
            "customer":"Lodge","origin":"Store","nature":"Work","payment_method":"Card","vat":"20"
        });
        let mut ids = Vec::new();

        for (activity, net, gross) in [
            ("Clocks", "100", "120"),
            ("Lamps", "200", "220"),
            ("Design", "10.005", "30.005"),
            ("Design", "15.006", "35.006"),
            ("Delivery", "40", "60"),
        ] {
            receipt["activity"] = json!(activity);
            receipt["net"] = json!(net);
            receipt["gross"] = json!(gross);

            ids.push(app.create("/api/receipts", &receipt).await["id"].clone());
        }

        let may = prepare(&app, json!({"period":"2025-05-01"})).await;
        let quiet = format!("/api/declarations/{}", may["declarations"][1]["id"]);

        let month = app.get(&quiet).await.1;

        assert_eq!(month["current"]["urssaf"], json!([]));
        assert_eq!(month["current"]["collected_net"], "0");
        assert_eq!(
            month["current"]["fiscal_categories"],
            json!(["bic_goods", "bnc_services"])
        );

        let april = prepare(&app, json!({"period":"2025-04-01"})).await;
        let tva = format!("/api/declarations/{}", april["declarations"][0]["id"]);
        let urssaf = format!("/api/declarations/{}", april["declarations"][1]["id"]);
        let prepared = app.get(&urssaf).await.1;

        assert_eq!(app.get(&tva).await.1["current"]["urssaf"], Value::Null);
        assert_eq!(prepared["current"]["collected_net"], "365.011");
        assert_eq!(
            prepared["current"]["urssaf"],
            json!([
                {"category":"bic_goods","net":"300","activities":[
                    {"activity":"Clocks","net":"100","receipt_ids":[ids[0]]},
                    {"activity":"Lamps","net":"200","receipt_ids":[ids[1]]}
                ]},
                {"category":"bnc_services","net":"25.011","activities":[
                    {"activity":"Design","net":"25.011","receipt_ids":[ids[2],ids[3]]}
                ]},
                {"category":null,"net":"40","activities":[
                    {"activity":"Delivery","net":"40","receipt_ids":[ids[4]]}
                ]}
            ])
        );
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn urssaf_turnover_matches_the_book_beyond_a_single_amount(pool: PgPool) {
        let app = TestApp::new(pool);
        let receipt = json!({
            "collection_date":"2025-04-04","customer":"Lodge","origin":"Store","nature":"Work",
            "activity":"Design","payment_method":"Card","vat":"0",
            "net":"40000000000000000000000000000","gross":"40000000000000000000000000000"
        });
        let settings = json!({
            "business_start":"2025-04-01","activities":[{"activity":"Design","category":"bnc_services"}]
        });

        app.create("/api/receipts", &receipt).await;
        app.create("/api/receipts", &receipt).await;
        assert_eq!(
            app.json("PATCH", "/api/settings/business", &settings).await.0,
            StatusCode::OK
        );

        let april = prepare(&app, json!({"period":"2025-04-01"})).await;
        let urssaf = format!("/api/declarations/{}", april["declarations"][0]["id"]);
        let detail = app.get(&urssaf).await.1;
        let book = app.get("/api/receipts").await.1;
        let category = &detail["current"]["urssaf"][0];

        assert_eq!(book["totals"]["net"], "80000000000000000000000000000");
        assert_eq!(category["net"], book["totals"]["net"]);
        assert_eq!(category["activities"][0]["net"], book["totals"]["net"]);
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn urssaf_filings_without_recorded_categories_keep_the_breakdown_unknown(pool: PgPool) {
        let id: i64 = sqlx::query_scalar(
            "INSERT INTO monthly_returns
                (authority, period, filing_date, amount, figures, receipt_entries, purchase_entries)
             VALUES ('urssaf', '2025-03-01', '2025-04-04', 0, '{}', '{}', '{}') RETURNING id",
        )
        .fetch_one(&pool)
        .await
        .unwrap();

        let app = TestApp::new(pool);
        let detail = app.get(&format!("/api/declarations/{id}")).await.1;

        assert_eq!(detail["current"]["urssaf"], json!([]));
        assert_eq!(detail["filed"]["urssaf"], Value::Null);
        assert_eq!(detail["declaration"]["urssaf_charges"], Value::Null);
        assert_eq!(detail["sources_changed"], false);
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn declarations_prepare_only_the_current_or_requested_month(pool: PgPool) {
        let current: String = sqlx::query_scalar("SELECT to_char(current_date, 'YYYY-MM-01')")
            .fetch_one(&pool)
            .await
            .unwrap();

        let app = TestApp::new(pool);
        let receipt = json!({
            "collection_date":"1000-04-04","vat_date":"1000-05-01","customer":"Lodge",
            "origin":"Store","nature":"Goods","activity":"Orbit","payment_method":"Card",
            "net":"500","vat":"100","gross":"600"
        });

        app.create("/api/receipts", &receipt).await;
        app.set_business_dates(json!({"business_start":"1000-03-19","vat_liability":{"from":"1000-04-15"}}))
            .await;

        let all = prepare(&app, json!({})).await;

        assert_eq!(all["missing_settings"], json!([]));
        assert_eq!(all["declarations"].as_array().unwrap().len(), 2);
        assert_eq!(all["declarations"][0]["period"], current);
        assert_eq!(all["declarations"][1]["period"], current);
        assert_eq!(prepare(&app, json!({})).await, all);

        for (period, expected) in [
            ("1000-02-01", vec![]),
            ("1000-03-01", vec!["urssaf"]),
            ("1000-04-01", vec!["tva", "urssaf"]),
            ("1000-05-01", vec!["tva", "urssaf"]),
        ] {
            let body = json!({"period":period});
            let result = prepare(&app, body.clone()).await;
            let rows = result["declarations"].as_array().unwrap();

            assert_eq!(result["missing_settings"], json!([]));
            assert_eq!(
                rows.iter()
                    .map(|row| row["authority"].as_str().unwrap())
                    .collect::<Vec<_>>(),
                expected
            );
            assert!(rows.iter().all(|row| row["period"] == period));
            assert_eq!(prepare(&app, body).await, result);
        }

        let all = prepare(&app, json!({})).await;
        let rows = all["declarations"].as_array().unwrap();

        assert_eq!(rows.len(), 7);
        assert_eq!(all["declarations"], app.get("/api/declarations").await.1);

        for (row, expected) in rows.iter().zip([0, 0, 0, 0, 1, 1, 0]) {
            let detail = app.get(&format!("/api/declarations/{}", row["id"])).await.1;

            assert_eq!(detail["current"]["receipts"].as_array().unwrap().len(), expected);
        }

        for period in ["1000-03-02", "9999-12-01"] {
            let (status, error) = app.json("POST", "/api/declarations", &json!({"period":period})).await;

            assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
            assert_eq!(error["code"], "invalid_input");
        }
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn declarations_distinguish_unknown_dates_from_exemption(pool: PgPool) {
        let app = TestApp::new(pool);
        let april = json!({"period":"2020-04-01"});

        for body in [json!({}), april.clone()] {
            assert_eq!(
                prepare(&app, body).await,
                json!({"declarations":[],"missing_settings":["business_start","vat_liability"]})
            );
        }

        app.set_business_dates(json!({"business_start":"2020-04-29"})).await;

        let unknown = prepare(&app, april.clone()).await;

        assert_eq!(unknown["missing_settings"], json!(["vat_liability"]));
        assert_eq!(unknown["declarations"].as_array().unwrap().len(), 1);
        assert_eq!(unknown["declarations"][0]["authority"], "urssaf");

        app.set_business_dates(json!({"vat_liability":"exempt"})).await;

        let exempt = prepare(&app, april.clone()).await;

        assert_eq!(exempt["missing_settings"], json!([]));
        assert_eq!(exempt["declarations"], unknown["declarations"]);
        assert_eq!(
            prepare(&app, json!({})).await["declarations"].as_array().unwrap().len(),
            2
        );

        app.set_business_dates(json!({"vat_liability":{"from":"2019-12-15"}}))
            .await;

        assert_eq!(
            prepare(&app, json!({"period":"2020-03-01"})).await["declarations"],
            json!([])
        );
        assert_eq!(
            prepare(&app, april).await["declarations"][1],
            unknown["declarations"][0]
        );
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

        let settings = json!({
            "business_start":"2020-04-01","vat_liability":{"from":"2020-04-01"},
            "activities":[{"activity":"Orbit","category":"bic_goods"}]
        });

        assert_eq!(
            app.json("PATCH", "/api/settings/business", &settings).await.0,
            StatusCode::OK
        );

        let april = &prepare(&app, json!({"period":"2020-04-01"})).await["declarations"];
        let all = prepare(&app, json!({})).await;

        assert_eq!(&all["declarations"].as_array().unwrap()[2..], april.as_array().unwrap());
        assert_eq!(all["declarations"], app.get("/api/declarations").await.1);
        assert_eq!(april[0]["authority"], "tva");
        assert_eq!(april[1]["authority"], "urssaf");
        assert_eq!(april[1]["status"], "preparing");

        let tva = format!("/api/declarations/{}", april[0]["id"]);
        let urssaf = format!("/api/declarations/{}", april[1]["id"]);
        let filing = json!({
            "filing_date":"2020-05-28","amount":"85","figures":[{"field":"bic_goods","amount":"500"}],
            "urssaf_charges":[{"activity":null,"social_contributions":"80","training":"5","versement_liberatoire":"0"}]
        });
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
            app.get(&format!("{urssaf}/filing-preview")).await,
            (StatusCode::OK, json!("unsupported"))
        );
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

        assert_eq!(
            app.json("POST", &format!("{tva}/filing"), &filing).await.0,
            StatusCode::UNPROCESSABLE_ENTITY
        );

        app.attach_filing_receipt(&tva).await;
        let vat = app
            .create(
                &format!("{tva}/filing"),
                &json!({"filing_date":"2020-05-15","amount":"100","figures":[{"field":"08","amount":"500"}]}),
            )
            .await;

        let due = app.create(&format!("{urssaf}/filing"), &filing).await;

        assert_eq!(vat["filing_receipt_ids"].as_array().unwrap().len(), 1);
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
        assert_eq!(before["filed"]["urssaf"][0]["net"], "500");
        assert_eq!(before["declaration"]["amount"], "85");
        assert_eq!(before["declaration"]["urssaf_charges"], filing["urssaf_charges"]);
        assert_eq!(before["declaration"]["figures"], filing["figures"]);

        app.set_business_dates(json!({"business_start":"2021-01-01","vat_liability":"exempt"}))
            .await;
        prepare(&app, json!({"period":"2020-04-01"})).await;
        assert_eq!(app.get(&urssaf).await.1, before);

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
        assert_eq!(after["current"]["urssaf"][0]["net"], "510");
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

        app.set_business_dates(json!({"business_start":"2020-03-01","vat_liability":{"from":"2020-03-01"}}))
            .await;

        let pair = &prepare(&app, month.clone()).await["declarations"];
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
        app.attach_filing_receipt(&urssaf).await;
        app.attach_filing_receipt(&vat).await;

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

        app.set_business_dates(json!({"business_start":null,"vat_liability":null}))
            .await;

        let result = prepare(&app, month).await;

        assert_eq!(result["declarations"], json!([credit, zero]));
        assert_eq!(prepare(&app, json!({})).await, result);
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn declarations_keep_partial_urssaf_charges_and_only_reported_attribution(pool: PgPool) {
        let app = TestApp::new(pool);

        app.set_business_dates(json!({"business_start":"2020-04-01","vat_liability":"exempt"}))
            .await;

        let april = prepare(&app, json!({"period":"2020-04-01"})).await;
        let path = format!("/api/declarations/{}", april["declarations"][0]["id"]);
        let mut filing = json!({"filing_date":"2020-05-28","amount":"85","figures":[]});

        app.attach_filing_receipt(&path).await;
        for invalid in [
            json!([]),
            json!([{"training":"-0.01"}]),
            json!([{"activity":"Orbit"}]),
            json!([{"training":"5"},{"training":"0"}]),
            json!([{"activity":"Orbit","training":"5"},{"activity":"Orbit","training":"0"}]),
        ] {
            filing["urssaf_charges"] = invalid;

            assert_eq!(
                app.json("POST", &format!("{path}/filing"), &filing).await.0,
                StatusCode::UNPROCESSABLE_ENTITY
            );
        }

        filing["urssaf_charges"] = json!([
            {"social_contributions":"80","versement_liberatoire":"0"},
            {"activity":"Orbit","social_contributions":"12.345"}
        ]);

        app.create(&format!("{path}/filing"), &filing).await;

        let detail = app.get(&path).await.1;

        assert_eq!(
            detail["declaration"]["urssaf_charges"],
            json!([
                {"activity":null,"social_contributions":"80","training":null,"versement_liberatoire":"0"},
                {"activity":"Orbit","social_contributions":"12.345","training":null,"versement_liberatoire":null}
            ])
        );
    }
}
