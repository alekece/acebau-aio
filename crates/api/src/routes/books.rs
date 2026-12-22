//! Downloads for the accounting books and purchase proofs.

use acebau_database::{
    Connection, Database,
    models::{Purchase, PurchaseFilter, Receipt, ReceiptFilter},
};
use axum::{extract::State, response::Response};
use tokio::sync::Semaphore;

use crate::{
    book::{Excel, Ledger},
    evidence::Evidence,
    file::{FileLibrary, FileRepr},
    json::JsonFile,
    query::Query,
    response::ErrorResponse,
};

static BOOKS: Semaphore = Semaphore::const_new(4);

/// Downloads all matching collections with exact decimal amounts and totals.
#[utoipa::path(
    get, path = "/api/receipts/export", tag = "receipts",
    params(ReceiptFilter),
    responses(
        (status = OK, description = "Excel receipts book", content((String = "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"), (JsonFile = "application/json"))),
        (status = PAYLOAD_TOO_LARGE, description = "The export exceeds the maximum file size for a JSON response", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "Malformed filter or Excel row or text limit exceeded", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The book cannot be generated", body = ErrorResponse),
    ),
)]
pub async fn export_receipts(
    State(mut database): State<Database>,
    State(library): State<FileLibrary>,
    Query(filter): Query<ReceiptFilter>,
    repr: FileRepr,
) -> Result<Response, ErrorResponse> {
    let permit = BOOKS.acquire().await.map_err(|_| ErrorResponse::unavailable())?;
    let (entries, totals) = database.repository::<Receipt>().entries(filter).await?;

    library
        .download(repr)
        .book::<Excel>("recettes", Receipt::book(entries, totals), permit)
        .await
}

/// Downloads all matching purchases with exact decimal amounts and totals.
#[utoipa::path(
    get, path = "/api/purchases/export", tag = "purchases",
    params(PurchaseFilter),
    responses(
        (status = OK, description = "Excel purchases book", content((String = "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"), (JsonFile = "application/json"))),
        (status = PAYLOAD_TOO_LARGE, description = "The export exceeds the maximum file size for a JSON response", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "Malformed filter or Excel row or text limit exceeded", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The book cannot be generated", body = ErrorResponse),
    ),
)]
pub async fn export_purchases(
    State(mut database): State<Database>,
    State(library): State<FileLibrary>,
    Query(filter): Query<PurchaseFilter>,
    repr: FileRepr,
) -> Result<Response, ErrorResponse> {
    let permit = BOOKS.acquire().await.map_err(|_| ErrorResponse::unavailable())?;
    let (entries, totals) = database.repository::<Purchase>().entries(filter).await?;

    library
        .download(repr)
        .book::<Excel>("depenses", Purchase::book(entries, totals), permit)
        .await
}

/// Downloads the current proofs and a manifest listing and counting missing files.
/// A storage failure after a binary download begins interrupts the stream.
#[utoipa::path(
    get, path = "/api/purchases/evidence", tag = "purchases",
    params(PurchaseFilter),
    responses(
        (status = OK, description = "ZIP of current proofs and manifest.json", content((String = "application/zip"), (JsonFile = "application/json"))),
        (status = PAYLOAD_TOO_LARGE, description = "The export exceeds the maximum file size for a JSON response", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "Malformed filter", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "Storage, the database or a download slot is unavailable", body = ErrorResponse),
    ),
)]
pub async fn export_evidence(
    State(database): State<Database>,
    State(library): State<FileLibrary>,
    Query(filter): Query<PurchaseFilter>,
    repr: FileRepr,
) -> Result<Response, ErrorResponse> {
    let download = library.download(repr);
    let archive = Evidence::archive(database, filter, library).await?;

    download.file("justificatifs.zip", "application/zip", archive).await
}

#[cfg(test)]
mod tests {
    use std::io::{Cursor, Read};

    use axum::{
        body::Body,
        http::{Request, StatusCode, header},
    };
    use serde_json::from_value;
    use sqlx::PgPool;
    use zip::ZipArchive;

    use crate::{json::JsonFile, testing::TestApp};

    const EXCEL: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet";

    impl TestApp {
        pub async fn archive(&self, path: &str, media_type: &str) -> ZipArchive<Cursor<Vec<u8>>> {
            let request = Request::get(path).body(Body::empty()).unwrap();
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
            let mut workbook = self.archive(path, EXCEL).await;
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
    async fn json_exports_have_the_download_name_and_respect_the_file_limit(pool: PgPool) {
        let app = TestApp::with_file_limit(pool.clone(), "64 KiB");
        let limited = TestApp::with_file_limit(pool, "64 B");

        for (path, filename, member) in [
            ("/api/receipts/export", "recettes.xlsx", "xl/worksheets/sheet1.xml"),
            ("/api/purchases/export", "depenses.xlsx", "xl/worksheets/sheet1.xml"),
            ("/api/purchases/evidence", "justificatifs.zip", "manifest.json"),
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

            let (status, _, error) = limited.send_json(request()).await;

            assert_eq!(status, StatusCode::PAYLOAD_TOO_LARGE);
            assert_eq!(error["code"], "file_too_large");
        }
    }
}
