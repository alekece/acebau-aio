//! Review Shopify Payments credits before reconciling receipts at their full amount.

use acebau_database::{
    Connection, Database, Record,
    models::{BankMovement, BankMovementId, payout::PayoutPreview},
};
use acebau_financial::payout::PayoutExport;
use axum::extract::State;
use serde::Deserialize;
use utoipa::ToSchema;

use crate::{json::Json, path::Path, response::ErrorResponse};

type BankMovementRecord = Record<BankMovement>;

#[derive(Deserialize, ToSchema)]
pub struct PayoutFile {
    /// UTF-8 transaction CSV, including column names.
    csv: String,
}

impl PayoutFile {
    fn parse(&self) -> Result<PayoutExport, ErrorResponse> {
        PayoutExport::parse(&self.csv).ok_or_else(ErrorResponse::invalid_input)
    }
}

#[derive(Deserialize, ToSchema)]
pub struct PayoutConfirmation {
    pub file: PayoutFile,
    pub payout_id: String,
}

/// Checks a Shopify Payments transaction export without storing it.
#[utoipa::path(
    post, path = "/api/bank-payouts/preview", tag = "bank",
    request_body = PayoutFile,
    responses(
        (status = OK, description = "Paid euro charges, possible credits and count of unsupported rows", body = PayoutPreview),
        (status = UNPROCESSABLE_ENTITY, description = "Unrecognized export", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "Database unavailable", body = ErrorResponse),
    ),
)]
pub async fn preview_payouts(
    State(mut database): State<Database>,
    Json(file): Json<PayoutFile>,
) -> Result<Json<PayoutPreview>, ErrorResponse> {
    Ok(Json(PayoutPreview::read(&mut database, file.parse()?).await?))
}

/// Confirms the gross, fee and net behind one credit. The receipt is matched separately.
#[utoipa::path(
    put, path = "/api/bank-movements/{movement_id}/payout", tag = "bank",
    params(("movement_id" = BankMovementId, Path, description = "The previewed credit")),
    request_body = PayoutConfirmation,
    responses(
        (status = OK, description = "The movement with its confirmed amounts", body = BankMovementRecord),
        (status = UNPROCESSABLE_ENTITY, description = "Invalid export, ambiguous or stale match", body = ErrorResponse),
        (status = CONFLICT, description = "Concurrent update", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "Database unavailable", body = ErrorResponse),
    ),
)]
pub async fn confirm_payout(
    State(mut database): State<Database>,
    Path(id): Path<BankMovementId>,
    Json(body): Json<PayoutConfirmation>,
) -> Result<Json<BankMovementRecord>, ErrorResponse> {
    Ok(Json(
        database
            .repository::<BankMovement>()
            .attach_payout(id, &body.payout_id, body.file.parse()?)
            .await?,
    ))
}

/// Removes the breakdown from an unreconciled credit.
#[utoipa::path(
    delete, path = "/api/bank-movements/{movement_id}/payout", tag = "bank",
    params(("movement_id" = BankMovementId, Path, description = "The bank credit")),
    responses(
        (status = OK, description = "The original credit", body = BankMovementRecord),
        (status = UNPROCESSABLE_ENTITY, description = "Absent or reconciled payout", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "Database unavailable", body = ErrorResponse),
    ),
)]
pub async fn detach_payout(
    State(mut database): State<Database>,
    Path(id): Path<BankMovementId>,
) -> Result<Json<BankMovementRecord>, ErrorResponse> {
    Ok(Json(database.repository::<BankMovement>().detach_payout(id).await?))
}

#[cfg(test)]
mod tests {
    use axum::http::StatusCode;
    use serde_json::json;
    use sqlx::PgPool;

    use crate::{routes::bank::tests::import_month, testing::TestApp};

    const PREVIEW: &str = "/api/bank-payouts/preview";
    const CSV: &str = "Type,Order,Payout Status,Payout Date,Payout ID,Amount,Fee,Net,Currency\ncharge,#24,paid,2030-02-01,8001,125.00,5.00,120.00,EUR\n";

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn gross_receipt_matches_a_net_credit_only_with_a_confirmed_payout(pool: PgPool) {
        let app = TestApp::with_file_limit(pool.clone(), "16 KiB");
        import_month(&app).await;
        let file = json!({"csv": CSV});

        assert_eq!(
            app.json("POST", PREVIEW, &json!({"csv":"anything"})).await.0,
            StatusCode::UNPROCESSABLE_ENTITY
        );
        assert!(app.json("POST", PREVIEW, &file).await.1["transactions"][0]["credit"].is_null());

        let id: i64 = sqlx::query_scalar(
            "UPDATE bank_movements SET description = 'Shopify 24' WHERE description ILIKE '%fac-100%' RETURNING id",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        let uri = format!("/api/bank-movements/{id}");
        let attach = format!("{uri}/payout");
        let body = json!({"file": file, "payout_id":"8001"});
        let (status, preview) = app.json("POST", PREVIEW, &file).await;

        assert_eq!(status, StatusCode::OK, "{preview}");
        assert_eq!(preview["transactions"][0]["credit"]["id"], id);
        let ambiguous = json!({"csv":format!("{CSV}charge,#25,paid,2030-02-01,8002,122,2,120,EUR\n")});
        let (_, preview) = app.json("POST", PREVIEW, &ambiguous).await;

        assert!(preview["transactions"][0]["credit"].is_null());
        let grouped = json!({"csv":format!(
            "{CSV}charge,#25,paid,2030-02-01,8002,72,2,70,EUR\ncharge,#26,paid,2030-02-01,8002,51,1,50,EUR\n"
        )});
        let (_, preview) = app.json("POST", PREVIEW, &grouped).await;

        assert_eq!(preview["skipped"], 2);
        assert_eq!(preview["transactions"].as_array().unwrap().len(), 1);
        assert!(preview["transactions"][0]["credit"].is_null());
        assert_eq!(
            app.json("PUT", &attach, &json!({"file":grouped, "payout_id":"8001"}))
                .await
                .0,
            StatusCode::UNPROCESSABLE_ENTITY
        );

        let receipt = app
            .create(
                "/api/receipts",
                &json!({
                    "collection_date":"2030-02-02","customer":"Studio Plume","activity":"Design","origin":"Store",
                    "nature":"Sale","payment_method":"Transfer","net":"105","vat":"20","gross":"125"
                }),
            )
            .await;
        let link = json!({"receipt":receipt["id"]});
        let classify = format!("{uri}/classification");

        assert_eq!(
            app.json("PUT", &classify, &link).await.0,
            StatusCode::UNPROCESSABLE_ENTITY
        );
        let (status, movement) = app.json("PUT", &attach, &body).await;

        assert_eq!(status, StatusCode::OK, "{movement}");
        assert_eq!(movement["payout_gross"], "125.00");
        assert_eq!(movement["payout_fee"], "5.00");
        assert_eq!(movement["amount"], "120.00");
        assert_eq!(
            app.json("PUT", &attach, &body).await.0,
            StatusCode::UNPROCESSABLE_ENTITY
        );
        assert_eq!(app.get(&format!("{uri}/candidates")).await.1[0]["id"], receipt["id"]);
        assert_eq!(app.json("PUT", &classify, &link).await.0, StatusCode::OK);
        assert_eq!(app.delete(&attach).await.0, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(
            app.json("PUT", &classify, &json!("unclassified")).await.0,
            StatusCode::OK
        );
        assert_eq!(app.delete(&attach).await.0, StatusCode::OK);
        let (_, book) = app.get("/api/receipts").await;

        assert_eq!(book["page"]["total"], 1);
        assert_eq!(book["totals"]["gross"], "125");
    }
}
