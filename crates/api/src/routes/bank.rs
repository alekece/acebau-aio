//! Tracked accounts and bank statements.

use acebau_database::{
    Connection, Database,
    models::FileId,
    views::bank::{BankAccountSummary, BankCashflow, StatementPreview},
};
use acebau_financial::statement::{Error as StatementError, Source};
use axum::extract::{FromRef, FromRequest, Request, State};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::{
    file::{FileLibrary, bank::StatementUpload},
    json::{Json, JsonFile},
    response::ErrorResponse,
};

#[derive(Deserialize, ToSchema)]
pub struct Confirmation {
    file: JsonFile,
    /// The confirmation from the preview of this PDF against the current history.
    confirmation: String,
}

impl<S: Send + Sync> FromRequest<S> for Confirmation
where
    FileLibrary: FromRef<S>,
{
    type Rejection = ErrorResponse;

    async fn from_request(request: Request, state: &S) -> Result<Self, ErrorResponse> {
        JsonFile::read(request, FileLibrary::from_ref(state).file_limit()).await
    }
}

#[derive(Serialize, ToSchema)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum Preview {
    Parsed(StatementPreview),
    Unsupported,
    Rejected { source: Source },
    Balance { source: Source },
    Totals { page: usize },
}

/// Lists confirmed statement accounts by IBAN and currency, including those with no movements.
#[utoipa::path(
    get, path = "/api/bank-accounts", tag = "bank",
    responses(
        (status = OK, description = "Confirmed accounts and their full movement counts", body = Vec<BankAccountSummary>),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn list_bank_accounts(
    State(mut database): State<Database>,
) -> Result<Json<Vec<BankAccountSummary>>, ErrorResponse> {
    Ok(Json(database.view::<BankAccountSummary>().fetch_all().await?))
}

/// Returns monthly account flows and totals by currency, ordered by account and month.
#[utoipa::path(
    get, path = "/api/bank-cashflow", tag = "bank",
    responses(
        (status = OK, description = "Balances and flows through each confirmed month", body = Vec<BankCashflow>),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn bank_cashflow(State(mut database): State<Database>) -> Result<Json<Vec<BankCashflow>>, ErrorResponse> {
    Ok(Json(database.view::<BankCashflow>().fetch_all().await?))
}

/// Checks every account in a Revolut Pro EUR PDF without retaining it.
/// A rejected document reports its first error. Only a consistent preview has a confirmation.
#[utoipa::path(
    post, path = "/api/bank-statements/preview", tag = "bank",
    request_body = JsonFile,
    responses(
        (status = OK, description = "Accounts and overlapping history or the first discrepancy", body = Preview),
        (status = UNPROCESSABLE_ENTITY, description = "Invalid file name or JSON content", body = ErrorResponse),
        (status = PAYLOAD_TOO_LARGE, description = "The upload exceeds the size limit", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database or storage cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn preview_statement(
    State(file_library): State<FileLibrary>,
    State(mut database): State<Database>,
    body: JsonFile,
) -> Result<Json<Preview>, ErrorResponse> {
    let upload = StatementUpload::receive(&file_library, body).await?;

    Ok(Json(match upload.import {
        Ok(import) => Preview::Parsed(import.preview(&mut database).await?),
        Err(StatementError::Unsupported) => Preview::Unsupported,
        Err(StatementError::Rejected(source)) => Preview::Rejected { source },
        Err(StatementError::Balance(source)) => Preview::Balance { source },
        Err(StatementError::Totals { page }) => Preview::Totals { page },
    }))
}

/// Confirms all accounts together. A fresh preview of a retained PDF returns the same file on confirmation.
#[utoipa::path(
    post, path = "/api/bank-statements", tag = "bank",
    request_body = Confirmation,
    responses(
        (status = OK, description = "The protected original's library identifier", body = FileId),
        (status = UNPROCESSABLE_ENTITY, description = "Invalid statement, missing or stale confirmation, or conflicting history", body = ErrorResponse),
        (status = PAYLOAD_TOO_LARGE, description = "The upload exceeds the size limit", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database or storage cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn confirm_statement(
    State(mut file_library): State<FileLibrary>,
    body: Confirmation,
) -> Result<Json<FileId>, ErrorResponse> {
    let upload = StatementUpload::receive(&file_library, body.file).await?;

    Ok(Json(upload.confirm(&mut file_library, &body.confirmation).await?))
}

#[cfg(test)]
pub(super) mod tests {
    use std::fs::read_dir;

    use axum::{
        body::Body,
        http::{Request, StatusCode},
    };
    use base64::{Engine as _, engine::general_purpose::STANDARD};
    use serde_json::{Value, json};
    use sqlx::PgPool;

    use crate::testing::TestApp;

    const DAY: &[u8] = include_bytes!("../../tests/fixtures/debits.pdf");
    const MONTH: &[u8] = include_bytes!("../../../financial/tests/fixtures/revolut_pro_fr_eur.pdf");
    const QUIET: &[u8] = include_bytes!("../../tests/fixtures/quiet_statement.pdf");
    const ACCOUNTS: &str = "/api/bank-accounts";
    const PREVIEW: &str = "/api/bank-statements/preview";
    const CONFIRM: &str = "/api/bank-statements";

    fn statement(bytes: &[u8]) -> Value {
        json!({"name":"statement.pdf","content":STANDARD.encode(bytes)})
    }

    fn changed(from: &[u8], to: &[u8]) -> Value {
        let mut bytes = DAY.to_vec();

        for offset in 0..=bytes.len() - from.len() {
            if bytes[offset..].starts_with(from) {
                bytes[offset..offset + from.len()].copy_from_slice(to);
            }
        }

        statement(&bytes)
    }

    async fn preview(app: &TestApp, file: &Value) -> Value {
        let (status, body) = app.json("POST", PREVIEW, file).await;

        assert_eq!(status, StatusCode::OK, "{body}");

        body
    }

    async fn confirm(app: &TestApp, file: &Value, preview: &Value, expected: StatusCode) -> Value {
        let payload = json!({"file":file, "confirmation":preview["confirmation"]});
        let (status, body) = app.json("POST", CONFIRM, &payload).await;

        assert_eq!(status, expected, "{body}");

        body
    }

    pub async fn import_month(app: &TestApp) -> Value {
        let file = statement(MONTH);
        let parsed = preview(app, &file).await;

        confirm(app, &file, &parsed, StatusCode::OK).await
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn overlapping_bank_statements_keep_both_debits_and_their_original(pool: PgPool) {
        let app = TestApp::with_file_limit(pool.clone(), "16 KiB");
        let day = statement(DAY);
        let month = statement(MONTH);
        let stale = preview(&app, &month).await;
        let first = preview(&app, &day).await;

        assert_eq!(first["status"], "parsed", "{first}");

        let account = &first["sections"][0]["statement"];

        assert_eq!(account["currency"], "EUR");
        assert_eq!(account["movements"][0]["date"], "2030-02-02");
        assert_eq!(account["movements"][1]["amount"], "-12.50");
        assert_eq!(account["closing"], "345.00");
        assert_eq!(
            app.json("POST", CONFIRM, &day).await.0,
            StatusCode::UNPROCESSABLE_ENTITY
        );
        confirm(&app, &month, &first, StatusCode::UNPROCESSABLE_ENTITY).await;

        let original = confirm(&app, &day, &first, StatusCode::OK).await;

        confirm(&app, &month, &stale, StatusCode::UNPROCESSABLE_ENTITY).await;

        let adjacent = preview(&app, &changed(b"2 f", b"3 f")).await;

        assert_eq!(adjacent["sections"][0]["overlaps"][0]["agrees"], false);
        assert!(adjacent["confirmation"].is_null());

        let next = preview(&app, &month).await;

        assert_eq!(next["sections"][0]["overlaps"][0]["file_id"], original);
        assert_eq!(next["sections"][0]["overlaps"][0]["agrees"], true, "{next}");
        assert_eq!(next["sections"][1]["overlaps"], json!([]));

        let second = confirm(&app, &month, &next, StatusCode::OK).await;

        for (file, id) in [(&day, &original), (&month, &second)] {
            let replay = preview(&app, file).await;

            assert_eq!(replay["original"], *id);
            assert_eq!(confirm(&app, file, &replay, StatusCode::OK).await, *id);
            assert_eq!(
                app.delete(&format!("/api/files/{id}")).await.1["code"],
                "protected_file"
            );
        }

        let request = Request::get(format!("/api/files/{original}/content"))
            .body(Body::empty())
            .unwrap();

        assert_eq!(app.send(request).await.2, DAY);

        let history: Vec<(i64, String)> =
            sqlx::query_as("SELECT count(*),sum(amount)::text FROM bank_movements GROUP BY iban ORDER BY iban")
                .fetch_all(&pool)
                .await
                .unwrap();

        assert_eq!(history, [(4, "85.00".to_owned()), (14, "292.00".to_owned())]);

        let sources: Vec<(i64, i32, i32)> = sqlx::query_as(
            "SELECT file_id, page, row_number FROM bank_movements WHERE amount = -12.50 ORDER BY position",
        )
        .fetch_all(&pool)
        .await
        .unwrap();

        assert_eq!(json!(sources), json!([[original, 1, 1], [original, 1, 2]]));

        let conflict = preview(&app, &changed(b"Azur", b"Vert")).await;

        assert_eq!(conflict["sections"][0]["overlaps"][0]["agrees"], false);
        assert!(conflict["confirmation"].is_null());
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM files")
                .fetch_one(&pool)
                .await
                .unwrap(),
            2
        );
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn bank_statement_rejections_report_the_first_problem(pool: PgPool) {
        let app = TestApp::with_file_limit(pool.clone(), "16 KiB");

        for (file, problem) in [
            (statement(b"other"), json!({"status":"unsupported"})),
            (
                changed(b"12,50", b"12,5x"),
                json!({"status":"rejected","source":{"page":1,"row":1}}),
            ),
            (
                changed(b"357,50", b"357,51"),
                json!({"status":"balance","source":{"page":1,"row":1}}),
            ),
            (
                changed(b"522 529 Tm (345,00", b"522 529 Tm (345,01"),
                json!({"status":"totals","page":1}),
            ),
        ] {
            assert_eq!(preview(&app, &file).await, problem);
            confirm(
                &app,
                &file,
                &json!({"confirmation":"invalid"}),
                StatusCode::UNPROCESSABLE_ENTITY,
            )
            .await;
        }

        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM files")
                .fetch_one(&pool)
                .await
                .unwrap(),
            0
        );
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn a_failure_in_the_second_account_rolls_back_the_whole_bank_statement(pool: PgPool) {
        let app = TestApp::with_file_limit(pool.clone(), "16 KiB");
        let month = statement(MONTH);
        let reviewed = preview(&app, &month).await;

        sqlx::query("ALTER TABLE bank_movements ADD CHECK (page < 3)")
            .execute(&pool)
            .await
            .unwrap();
        confirm(&app, &month, &reviewed, StatusCode::SERVICE_UNAVAILABLE).await;

        assert_eq!(preview(&app, &month).await, reviewed);
        assert_eq!(read_dir(app.storage_dir()).unwrap().count(), 0);

        let counts: (i64, i64, i64) = sqlx::query_as(
            "SELECT (SELECT count(*) FROM files), (SELECT count(*) FROM bank_statements),
                    (SELECT count(*) FROM bank_movements)",
        )
        .fetch_one(&pool)
        .await
        .unwrap();

        assert_eq!(counts, (0, 0, 0));
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn bank_account_summaries_include_quiet_accounts_and_count_overlaps_once(pool: PgPool) {
        let app = TestApp::with_file_limit(pool, "16 KiB");
        let day = statement(DAY);
        let quiet = statement(QUIET);
        let previewed_day = preview(&app, &day).await;
        let previewed_quiet = preview(&app, &quiet).await;

        assert_eq!(app.get(ACCOUNTS).await, (StatusCode::OK, json!([])));

        confirm(&app, &day, &previewed_day, StatusCode::OK).await;
        confirm(&app, &quiet, &previewed_quiet, StatusCode::OK).await;

        let expected = (
            StatusCode::OK,
            json!([
                {"iban":"FR4900000000000000000000001", "currency":"EUR", "movement_count":2,"bank_name":"Revolut","bic":null},
                {"iban":"FR7600000000000000000000000", "currency":"EUR", "movement_count":0,"bank_name":"Revolut","bic":null}
            ]),
        );

        assert_eq!(app.get(ACCOUNTS).await, expected);

        let overlapping = changed(b"de 2 f", b"de 1 f");
        let previewed_overlap = preview(&app, &overlapping).await;

        assert_eq!(previewed_overlap["sections"][0]["overlaps"][0]["agrees"], true);
        assert_eq!(app.get(ACCOUNTS).await, expected);

        let original = confirm(&app, &overlapping, &previewed_overlap, StatusCode::OK).await;
        let replay = preview(&app, &overlapping).await;

        assert_eq!(confirm(&app, &overlapping, &replay, StatusCode::OK).await, original);
        assert_eq!(app.get(ACCOUNTS).await, expected);
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn monthly_cashflow_preserves_balances_and_counts_internal_transfers_only_by_account(pool: PgPool) {
        let app = TestApp::with_file_limit(pool.clone(), "16 KiB");
        let file = import_month(&app).await;
        let history = "/api/bank-cashflow";
        let (status, recorded) = app.get(history).await;

        assert_eq!(status, StatusCode::OK, "{recorded}");
        assert_eq!(recorded[0]["balance"], "727.00");
        assert_eq!(recorded[0]["change"], "377.00");

        sqlx::query(
            "INSERT INTO bank_statements(file_id, iban, currency, start_date, end_date, opening, closing)
             SELECT $1, iban, 'USD', '2029-11-01', '2029-12-28',
                    CASE WHEN iban LIKE 'FR49%' THEN 710 ELSE 2700 END,
                    CASE WHEN iban LIKE 'FR49%' THEN 2327.60 ELSE 3200 END
             FROM bank_statements WHERE file_id = $1",
        )
        .bind(file.as_i64().unwrap())
        .execute(&pool)
        .await
        .unwrap();

        sqlx::query(
            "INSERT INTO bank_movements
             (file_id, page, row_number, iban, currency, booked_on, position, description, amount, balance, category)
             SELECT file_id, 10, n, iban, currency, '2029-12-01', n, 'Orbit',
                    CASE n WHEN 1 THEN 2117.60 WHEN 2 THEN -500 ELSE 500 END,
                    CASE n WHEN 1 THEN 2827.60 WHEN 2 THEN 2327.60 ELSE 3200 END,
                    CASE WHEN n > 1 THEN 'reserve_transfer'::bank_category END
             FROM bank_statements CROSS JOIN generate_series(1, 3) AS n
             WHERE currency = 'USD' AND (iban LIKE 'FR49%') = (n < 3)",
        )
        .execute(&pool)
        .await
        .unwrap();

        let (status, totals) = app.get(history).await;

        assert_eq!(status, StatusCode::OK, "{totals}");
        let other = totals
            .as_array()
            .unwrap()
            .iter()
            .filter(|row| row["currency"] == "USD")
            .collect::<Vec<_>>();
        assert_eq!(other.len(), 6);
        assert_eq!(other[0]["balance"], "3410");
        assert_eq!(other[0]["incoming"], "0");
        assert_eq!(other[1]["through"], "2029-12-28");
        assert_eq!(other[1]["balance"], "5527.60");
        assert_eq!(other[1]["change"], "2117.60");
        assert_eq!(other[1]["incoming"], "2117.60");
        assert_eq!(other[1]["outgoing"], "0");
        let professional = other.iter().find(|row| row["balance"] == "2327.60").unwrap();
        let reserve = other.iter().find(|row| row["balance"] == "3200").unwrap();

        assert_eq!(professional["outgoing"], "500");
        assert_eq!(reserve["incoming"], "500");
    }
}
