//! Downloads for the accounting books and purchase proofs.

use acebau_database::{
    Connection, Database,
    models::{Purchase, PurchaseFilter, Receipt, ReceiptFilter},
};
use axum::{
    extract::State,
    http::header,
    response::{IntoResponse, Response},
};
use tokio::task::spawn_blocking;

use crate::{
    book::{Book, BookFormat, Excel, Ledger},
    evidence::Evidence,
    file::FileLibrary,
    query::Query,
    response::ErrorResponse,
};

impl<Rows: ExactSizeIterator<Item = Vec<String>> + Send + 'static> Book<Rows> {
    async fn download<F: BookFormat>(self, filename: &str) -> Result<Response, ErrorResponse> {
        let disposition = format!("attachment; filename={filename}.{}", F::EXTENSION);

        let bytes = spawn_blocking(move || F::encode(self).map_err(|_| ErrorResponse::unavailable()))
            .await
            .map_err(|_| ErrorResponse::unavailable())??;

        Ok((
            [
                (header::CONTENT_TYPE, F::MEDIA_TYPE),
                (header::CONTENT_DISPOSITION, &disposition),
            ],
            bytes,
        )
            .into_response())
    }
}

/// Downloads all matching collections with exact decimal amounts and totals.
#[utoipa::path(
    get, path = "/api/receipts/export", tag = "receipts",
    params(ReceiptFilter),
    responses(
        (status = OK, description = "Excel receipts book", body = String, content_type = "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"),
        (status = UNPROCESSABLE_ENTITY, description = "Malformed filter", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The book cannot be generated", body = ErrorResponse),
    ),
)]
pub async fn export_receipts(
    State(mut database): State<Database>,
    Query(filter): Query<ReceiptFilter>,
) -> Result<Response, ErrorResponse> {
    let (entries, totals) = database.repository::<Receipt>().entries(filter).await?;

    Receipt::book(entries, totals).download::<Excel>("recettes").await
}

/// Downloads all matching purchases with exact decimal amounts and totals.
#[utoipa::path(
    get, path = "/api/purchases/export", tag = "purchases",
    params(PurchaseFilter),
    responses(
        (status = OK, description = "Excel purchases book", body = String, content_type = "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"),
        (status = UNPROCESSABLE_ENTITY, description = "Malformed filter", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The book cannot be generated", body = ErrorResponse),
    ),
)]
pub async fn export_purchases(
    State(mut database): State<Database>,
    Query(filter): Query<PurchaseFilter>,
) -> Result<Response, ErrorResponse> {
    let (entries, totals) = database.repository::<Purchase>().entries(filter).await?;

    Purchase::book(entries, totals).download::<Excel>("depenses").await
}

/// Downloads the current proofs and a manifest listing and counting missing files.
#[utoipa::path(
    get, path = "/api/purchases/evidence", tag = "purchases",
    params(PurchaseFilter),
    responses(
        (status = OK, description = "ZIP of current proofs and manifest.json", body = String, content_type = "application/zip"),
        (status = UNPROCESSABLE_ENTITY, description = "Malformed filter", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database or storage cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn export_evidence(
    State(database): State<Database>,
    State(library): State<FileLibrary>,
    Query(filter): Query<PurchaseFilter>,
) -> Result<Response, ErrorResponse> {
    let archive = Evidence::selected(database, filter).await?.archive(library)?;

    Ok((
        [
            (header::CONTENT_TYPE, "application/zip"),
            (header::CONTENT_DISPOSITION, "attachment; filename=justificatifs.zip"),
        ],
        archive,
    )
        .into_response())
}

#[cfg(test)]
mod tests {
    use std::io::{Cursor, Read};

    use axum::{
        body::Body,
        http::{Request, StatusCode, header},
    };
    use zip::ZipArchive;

    use crate::testing::TestApp;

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
}
