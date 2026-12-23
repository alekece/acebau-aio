//! Downloads for the accounting books and purchase proofs.

use acebau_database::{
    Connection, Database,
    models::{Purchase, PurchaseFilter, PurchaseId, Receipt, ReceiptFilter},
    views::BookEntry,
};
use axum::{extract::State, response::Response};
use serde::{Deserialize, Deserializer, de::Error};
use utoipa::ToSchema;

use crate::{
    book::{ExportFormat, Ledger},
    evidence::Evidence,
    export::ExportSlot,
    file::{FileLibrary, FileRepr},
    json::{Json, JsonFile},
    language::{Language, LanguageQuery},
    query::Query,
    response::ErrorResponse,
};

/// Identifiers of purchases selected for an evidence download.
#[derive(Deserialize, ToSchema)]
pub struct PurchaseSelection {
    #[serde(deserialize_with = "PurchaseSelection::nonempty_ids")]
    #[schema(min_items = 1)]
    purchase_ids: Vec<PurchaseId>,
}

impl PurchaseSelection {
    fn nonempty_ids<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Vec<PurchaseId>, D::Error> {
        let ids = Vec::deserialize(deserializer)?;

        if ids.is_empty() {
            return Err(D::Error::custom("at least one purchase identifier is required"));
        }

        Ok(ids)
    }
}

/// Downloads all matching collections with exact decimal amounts and totals.
#[utoipa::path(
    get, path = "/api/receipts/export", tag = "receipts",
    params(ReceiptFilter, LanguageQuery),
    responses(
        (status = OK, description = "XLSX receipts book", content((String = "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"), (JsonFile = "application/json"))),
        (status = PAYLOAD_TOO_LARGE, description = "The export exceeds the maximum file size for a JSON response", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "Invalid filter or language, or XLSX row or text limit exceeded", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "Too many exports are in progress or the book cannot be prepared", body = ErrorResponse),
    ),
)]
pub async fn export_receipts(
    State(mut database): State<Database>,
    State(file_library): State<FileLibrary>,
    Query(filter): Query<ReceiptFilter>,
    language: Language,
    repr: FileRepr,
    slot: ExportSlot,
) -> Result<Response, ErrorResponse> {
    let selection = database.view::<BookEntry<Receipt>>().find_with_summary(filter).await?;

    Ledger::new(language)
        .book(selection)
        .download::<ExportFormat>(file_library.download(repr), slot)
        .await
}

/// Downloads all matching purchases with exact decimal amounts and totals.
#[utoipa::path(
    get, path = "/api/purchases/export", tag = "purchases",
    params(PurchaseFilter, LanguageQuery),
    responses(
        (status = OK, description = "XLSX purchases book", content((String = "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"), (JsonFile = "application/json"))),
        (status = PAYLOAD_TOO_LARGE, description = "The export exceeds the maximum file size for a JSON response", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "Invalid filter or language, or XLSX row or text limit exceeded", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "Too many exports are in progress or the book cannot be prepared", body = ErrorResponse),
    ),
)]
pub async fn export_purchases(
    State(mut database): State<Database>,
    State(file_library): State<FileLibrary>,
    Query(filter): Query<PurchaseFilter>,
    language: Language,
    repr: FileRepr,
    slot: ExportSlot,
) -> Result<Response, ErrorResponse> {
    let selection = database.view::<BookEntry<Purchase>>().find_with_summary(filter).await?;

    Ledger::new(language)
        .book(selection)
        .download::<ExportFormat>(file_library.download(repr), slot)
        .await
}

/// Downloads the current proofs and a manifest listing and counting missing files.
/// A storage failure after a binary download begins interrupts the stream.
#[utoipa::path(
    get, path = "/api/purchases/evidence", tag = "purchases",
    params(PurchaseFilter, LanguageQuery),
    responses(
        (status = OK, description = "ZIP of current proofs and manifest.json", content((String = "application/zip"), (JsonFile = "application/json"))),
        (status = PAYLOAD_TOO_LARGE, description = "The export exceeds the maximum file size for a JSON response", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "Invalid filter or language", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "Too many exports are in progress or supporting documents cannot be retrieved", body = ErrorResponse),
    ),
)]
pub async fn export_evidence(
    State(database): State<Database>,
    State(file_library): State<FileLibrary>,
    Query(filter): Query<PurchaseFilter>,
    language: Language,
    repr: FileRepr,
    slot: ExportSlot,
) -> Result<Response, ErrorResponse> {
    Evidence::from_database(database, filter)
        .await?
        .download(file_library, repr, language, slot)
        .await
}

/// Downloads current proofs for the requested purchases that match the filters and a manifest
/// listing and counting missing files. A storage failure after a binary download begins interrupts the stream.
#[utoipa::path(
    post, path = "/api/purchases/evidence", tag = "purchases",
    params(PurchaseFilter, LanguageQuery),
    request_body = PurchaseSelection,
    responses(
        (status = OK, description = "ZIP of current proofs and manifest.json", content((String = "application/zip"), (JsonFile = "application/json"))),
        (status = PAYLOAD_TOO_LARGE, description = "The export exceeds the maximum file size for a JSON response", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "Invalid filter, language or purchase selection", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "Too many exports are in progress or supporting documents cannot be retrieved", body = ErrorResponse),
    ),
)]
pub async fn export_selected_evidence(
    State(database): State<Database>,
    State(file_library): State<FileLibrary>,
    Query(filter): Query<PurchaseFilter>,
    language: Language,
    repr: FileRepr,
    slot: ExportSlot,
    Json(selection): Json<PurchaseSelection>,
) -> Result<Response, ErrorResponse> {
    let filter = PurchaseFilter {
        ids: Some(selection.purchase_ids),
        ..filter
    };

    Evidence::from_database(database, filter)
        .await?
        .download(file_library, repr, language, slot)
        .await
}

#[cfg(test)]
mod tests {
    use std::io::{Cursor, Read};

    use axum::{
        body::Body,
        extract::FromRequestParts,
        http::{Request, StatusCode, header},
    };
    use serde_json::from_value;
    use sqlx::PgPool;
    use zip::ZipArchive;

    use crate::{export::ExportSlot, json::JsonFile, testing::TestApp};

    const XLSX: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet";

    impl TestApp {
        pub async fn archive(&self, path: &str, media_type: &str) -> ZipArchive<Cursor<Vec<u8>>> {
            let request = Request::get(path).body(Body::empty()).unwrap();

            self.download_archive(request, media_type).await
        }

        pub async fn download_archive(&self, request: Request<Body>, media_type: &str) -> ZipArchive<Cursor<Vec<u8>>> {
            let (status, headers, bytes) = self.send(request).await;

            assert_eq!(status, StatusCode::OK);
            assert_eq!(headers[header::CONTENT_TYPE], media_type);
            assert!(
                headers[header::CONTENT_DISPOSITION]
                    .to_str()
                    .unwrap()
                    .starts_with("attachment;")
            );

            ZipArchive::new(Cursor::new(bytes)).unwrap()
        }

        pub async fn assert_workbook(&self, path: &str, cells: &[(&str, &str)]) {
            let mut workbook = self.archive(path, XLSX).await;
            let mut strings = String::new();
            let mut sheet = String::new();

            workbook
                .by_name("xl/sharedStrings.xml")
                .unwrap()
                .read_to_string(&mut strings)
                .unwrap();
            workbook
                .by_name("xl/worksheets/sheet1.xml")
                .unwrap()
                .read_to_string(&mut sheet)
                .unwrap();

            assert!(!sheet.contains("<f>"));

            for (cell, expected) in cells {
                let index = strings
                    .split("<si>")
                    .skip(1)
                    .position(|item| item.starts_with(&format!("<t>{expected}</t>")))
                    .unwrap_or_else(|| panic!("{expected} absent from {strings}"));

                let (_, rest) = sheet
                    .split_once(&format!("<c r=\"{cell}\""))
                    .unwrap_or_else(|| panic!("{cell} absent from {sheet}"));

                assert!(
                    rest.split_once("</c>").unwrap().0.contains(&format!("<v>{index}</v>")),
                    "expected {expected} at {cell} in {sheet}"
                );
            }
        }
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn books_and_evidence_share_capacity_within_one_api(pool: PgPool) {
        let app = TestApp::new(pool.clone());
        let other = TestApp::new(pool);
        let (mut parts, _) = Request::new(()).into_parts();
        let slot = ExportSlot::from_request_parts(&mut parts, &app.exports).await.unwrap();

        for path in [
            "/api/purchases/evidence",
            "/api/receipts/export",
            "/api/purchases/export",
        ] {
            let (status, error) = app.get(path).await;

            assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{path}");
            assert_eq!(error["code"], "unavailable");
        }

        other.archive("/api/receipts/export", XLSX).await;
        drop(slot);
        app.archive("/api/purchases/evidence", "application/zip").await;
        app.archive("/api/purchases/export", XLSX).await;
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn export_language_selects_names_and_worksheets(pool: PgPool) {
        let app = TestApp::new(pool);

        for (path, filename, sheet) in [
            ("/api/receipts/export?language=fr", "recettes.xlsx", "Recettes"),
            ("/api/purchases/export?language=fr", "depenses.xlsx", "Dépenses"),
            ("/api/receipts/export?language=en", "receipts.xlsx", "Receipts"),
            ("/api/purchases/export?language=en", "purchases.xlsx", "Purchases"),
        ] {
            let (status, headers, body) = app.send(Request::get(path).body(Body::empty()).unwrap()).await;
            let mut workbook = ZipArchive::new(Cursor::new(body)).unwrap();
            let mut xml = String::new();

            workbook
                .by_name("xl/workbook.xml")
                .unwrap()
                .read_to_string(&mut xml)
                .unwrap();

            assert_eq!(status, StatusCode::OK);
            assert_eq!(
                headers[header::CONTENT_DISPOSITION],
                format!("attachment; filename={filename}")
            );
            assert!(xml.contains(&format!("name=\"{sheet}\"")));
        }

        let (status, _) = app.get("/api/purchases/evidence?language=unknown").await;

        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn explicit_language_overrides_the_preferred_language(pool: PgPool) {
        let app = TestApp::new(pool);

        for (path, languages, filename) in [
            ("/api/purchases/evidence", "fr-CA, en;q=0.8", "justificatifs.zip"),
            ("/api/purchases/evidence", "fr;q=0.2, en", "evidence.zip"),
            ("/api/purchases/evidence", "de, fr;q=0", "evidence.zip"),
            ("/api/purchases/evidence?language=en", "fr", "evidence.zip"),
        ] {
            let request = Request::get(path)
                .header(header::ACCEPT_LANGUAGE, languages)
                .body(Body::empty())
                .unwrap();

            let (status, headers, _) = app.send(request).await;

            assert_eq!(status, StatusCode::OK);
            assert_eq!(
                headers[header::CONTENT_DISPOSITION],
                format!("attachment; filename={filename}")
            );
            assert!(headers[header::VARY].to_str().unwrap().contains("Accept-Language"));
        }
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn json_exports_have_the_download_name_and_respect_the_file_limit(pool: PgPool) {
        let app = TestApp::with_file_limit(pool.clone(), "64 KiB");

        for (path, filename, member) in [
            ("/api/receipts/export", "receipts.xlsx", "xl/worksheets/sheet1.xml"),
            ("/api/purchases/export", "purchases.xlsx", "xl/worksheets/sheet1.xml"),
            ("/api/purchases/evidence", "evidence.zip", "manifest.json"),
            (
                "/api/purchases/evidence?language=fr",
                "justificatifs.zip",
                "manifest.json",
            ),
            (
                "/api/purchases/export?language=fr",
                "depenses.xlsx",
                "xl/worksheets/sheet1.xml",
            ),
        ] {
            let request = || {
                Request::get(path)
                    .header(header::ACCEPT, "application/json")
                    .body(Body::empty())
                    .unwrap()
            };

            let (status, headers, body) = app.send_json(request()).await;

            assert_eq!(status, StatusCode::OK);
            assert_eq!(headers[header::CONTENT_TYPE], "application/json");

            let file = from_value::<JsonFile>(body).unwrap();
            let (name, bytes) = file.into_bytes().unwrap();
            let mut archive = ZipArchive::new(Cursor::new(bytes)).unwrap();

            assert_eq!(name.as_str(), filename);
            assert!(archive.by_name(member).is_ok());

            let limited = TestApp::with_file_limit(pool.clone(), "64 B");
            let (status, _, error) = limited.send_json(request()).await;

            assert_eq!(status, StatusCode::PAYLOAD_TOO_LARGE);
            assert_eq!(error["code"], "file_too_large");
        }
    }
}
