//! Complete accounting books and purchase evidence for a selection.

use std::{
    collections::HashMap,
    fmt::Display,
    io::{self, Write},
};

use acebau_database::{
    Connection, Database, Identity, IsolationLevel, Record,
    models::{
        BookEntry, File, FileId, Purchase, PurchaseFilter, PurchaseTotals, Receipt, ReceiptFilter, ReceiptTotals,
        VatBox, VatStatus,
    },
};
use axum::{
    body::{Body, Bytes},
    extract::State,
    http::header,
    response::{IntoResponse, Response},
};
use futures_util::{StreamExt, stream::once};
use rust_xlsxwriter::{Format, Workbook, XlsxError};
use serde::Serialize;
use serde_json::to_writer_pretty;
use tokio::{io::duplex, runtime::Handle, sync::Semaphore, task::spawn_blocking};
use tokio_util::io::{ReaderStream, SyncIoBridge};
use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

use crate::{file::FileLibrary, query::Query, response::ErrorResponse};

const EXCEL: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet";

#[derive(Serialize)]
struct Manifest {
    missing: usize,
    purchases: Vec<Proof>,
}

#[derive(Serialize)]
struct Proof {
    purchase_id: i64,
    reference: String,
    file: Option<String>,
}

struct Evidence {
    purchases: Vec<Record<Purchase>>,
    files: HashMap<FileId, File>,
}

impl Evidence {
    async fn selected(mut database: Database, filter: PurchaseFilter) -> Result<Self, ErrorResponse> {
        let mut transaction = database.begin_with(IsolationLevel::RepeatableRead).await?;
        let purchases = transaction.repository::<Purchase>().find(filter).await?;

        let ids = purchases
            .iter()
            .filter_map(|p| p.evidence_ids.first().copied())
            .collect::<Vec<_>>();

        let records = transaction.repository::<File>().fetch_many(&ids).await?;

        transaction.commit().await?;

        let files = records.into_iter().map(|record| (record.id, record.data)).collect();

        Ok(Self { purchases, files })
    }

    fn archive(self, library: FileLibrary) -> Result<Body, ErrorResponse> {
        static DOWNLOADS: Semaphore = Semaphore::const_new(4);

        let permit = DOWNLOADS.try_acquire().map_err(|_| ErrorResponse::unavailable())?;
        let (reader, writer) = duplex(64 * 1024);

        let task = spawn_blocking(move || {
            let _permit = permit;

            self.write_archive(library, SyncIoBridge::new(writer))
        });

        let completion = once(async move {
            task.await.map_err(io::Error::other)??;

            Ok(Bytes::new())
        });

        Ok(Body::from_stream(ReaderStream::new(reader).chain(completion)))
    }

    fn write_archive(self, library: FileLibrary, writer: impl Write) -> io::Result<()> {
        let runtime = Handle::current();
        let options = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
        let mut archive = ZipWriter::new_stream(writer);
        let mut purchases = Vec::new();

        for purchase in self.purchases {
            let mut proof = Proof {
                purchase_id: purchase.id.0,
                reference: purchase.payment.reference.to_string(),
                file: None,
            };

            if let Some(id) = purchase.evidence_ids.first()
                && let Some(file) = self.files.get(id)
                && let Some(content) = runtime
                    .block_on(library.stored_content(file))
                    .map_err(|_| io::Error::other("evidence unavailable"))?
            {
                let extension = file
                    .extension
                    .as_deref()
                    .filter(|ext| matches!(*ext, "pdf" | "jpg" | "jpeg" | "png"))
                    .unwrap_or("bin");

                let name = format!("{}-{}.{extension}", purchase.id.0, id.0);
                let mut source = runtime.block_on(content.into_std());

                archive.start_file(&name, options)?;
                io::copy(&mut source, &mut archive)?;
                proof.file = Some(name);
            }

            purchases.push(proof);
        }

        let manifest = Manifest {
            missing: purchases.iter().filter(|p| p.file.is_none()).count(),
            purchases,
        };

        archive.start_file("manifest.json", options)?;
        to_writer_pretty(&mut archive, &manifest)?;
        archive.finish()?;

        Ok(())
    }
}

trait Ledger: Identity + Sized + 'static
where
    Self::Id: Display,
{
    type Totals: Send + 'static;
    const ATTACHMENT: &'static str;
    const NAME: &'static str;
    const COLUMNS: &'static [&'static str];
    const AMOUNTS: u16;
    fn cells(&self) -> Vec<String>;
    fn totals(totals: Self::Totals) -> Vec<String>;

    async fn download(entries: Vec<BookEntry<Self>>, totals: Self::Totals) -> Result<Response, ErrorResponse> {
        let bytes = spawn_blocking(move || Self::workbook(entries, totals))
            .await
            .map_err(|_| ErrorResponse::unavailable())?
            .map_err(|_| ErrorResponse::unavailable())?;

        Ok((
            [
                (header::CONTENT_TYPE, EXCEL),
                (header::CONTENT_DISPOSITION, Self::ATTACHMENT),
            ],
            bytes,
        )
            .into_response())
    }

    fn workbook(entries: Vec<BookEntry<Self>>, totals: Self::Totals) -> Result<Vec<u8>, XlsxError> {
        let mut workbook = Workbook::new();
        let sheet = workbook.add_worksheet();
        let bold = Format::new().set_bold();

        let headings = ["ID", "Écriture", "Date de saisie", "Motif de correction", "Référence"]
            .into_iter()
            .chain(Self::COLUMNS.iter().copied());

        sheet
            .set_name(Self::NAME)?
            .set_freeze_panes(1, 0)?
            .write_row_with_format(0, 0, headings, &bold)?;

        let total_row = entries.len() as u32 + 1;

        for (row, entry) in (1..).zip(entries) {
            let metadata = [
                entry.record.id.to_string(),
                entry.entry_id.to_string(),
                entry.recorded_on.to_string(),
                entry.reason.map(|reason| reason.to_string()).unwrap_or_default(),
                entry
                    .invoice_reference
                    .map(|reference| reference.to_string())
                    .unwrap_or_default(),
            ];

            sheet.write_row(row, 0, metadata.into_iter().chain(entry.record.cells()))?;
        }

        sheet
            .write_string_with_format(total_row, 0, "Total", &bold)?
            .write_row_with_format(total_row, Self::AMOUNTS, Self::totals(totals), &bold)?
            .autofit();

        workbook.save_to_buffer()
    }
}

impl Ledger for Receipt {
    type Totals = ReceiptTotals;
    const ATTACHMENT: &'static str = "attachment; filename=recettes.xlsx";
    const NAME: &'static str = "Recettes";
    const COLUMNS: &'static [&'static str] = &[
        "Encaissement",
        "Émission",
        "Date de TVA",
        "Client",
        "Origine",
        "Nature",
        "Activité",
        "Paiement",
        "HT (€)",
        "TVA (€)",
        "TTC (€)",
    ];
    const AMOUNTS: u16 = 13;

    fn cells(&self) -> Vec<String> {
        vec![
            self.collection_date.to_string(),
            self.issue_date.map(|d| d.to_string()).unwrap_or_default(),
            self.vat_date.map(|d| d.to_string()).unwrap_or_default(),
            self.customer.to_string(),
            self.origin.to_string(),
            self.nature.to_string(),
            self.activity.to_string(),
            self.payment_method.to_string(),
            self.net.value().to_string(),
            self.vat.value().to_string(),
            self.gross.value().to_string(),
        ]
    }

    fn totals(totals: ReceiptTotals) -> Vec<String> {
        vec![totals.net, totals.vat, totals.gross]
    }
}

impl Ledger for Purchase {
    type Totals = PurchaseTotals;
    const ATTACHMENT: &'static str = "attachment; filename=depenses.xlsx";
    const NAME: &'static str = "Dépenses";
    const COLUMNS: &'static [&'static str] = &[
        "Règlement",
        "Émission",
        "Fournisseur",
        "Catégorie",
        "Activité",
        "Paiement",
        "Part professionnelle",
        "Justification",
        "Statut TVA",
        "Case",
        "Période initiale",
        "Déduction",
        "Motif de rattrapage",
        "HT (€)",
        "TVA (€)",
        "Autres taxes (€)",
        "TTC (€)",
        "TVA retenue (€)",
    ];
    const AMOUNTS: u16 = 18;

    fn cells(&self) -> Vec<String> {
        let payment = &self.payment;

        vec![
            payment.payment_date.to_string(),
            payment.issue_date.to_string(),
            payment.supplier.to_string(),
            payment.category.to_string(),
            payment.activity.as_ref().map_or("Commune", |v| v.as_str()).to_owned(),
            payment.payment_method.to_string(),
            payment.professional_share.to_string(),
            payment
                .supporting_note
                .as_ref()
                .map(ToString::to_string)
                .unwrap_or_default(),
            match payment.vat_status {
                VatStatus::Pending => "En attente",
                VatStatus::Excluded => "Exclue",
                VatStatus::Retained => "Retenue",
            }
            .to_owned(),
            match payment.vat_box {
                None => "",
                Some(VatBox::Equipment) => "19",
                Some(VatBox::Other) => "20",
            }
            .to_owned(),
            payment.original_month.map(|d| d.to_string()).unwrap_or_default(),
            payment.deduction_month.map(|d| d.to_string()).unwrap_or_default(),
            payment
                .catch_up_reason
                .as_ref()
                .map(ToString::to_string)
                .unwrap_or_default(),
            payment.net.value().to_string(),
            payment.vat.value().to_string(),
            payment.other_taxes.value().to_string(),
            payment.gross.value().to_string(),
            payment.retained_vat.value().to_string(),
        ]
    }

    fn totals(totals: PurchaseTotals) -> Vec<String> {
        vec![
            totals.net,
            totals.vat,
            totals.other_taxes,
            totals.gross,
            totals.retained_vat,
        ]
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

    Receipt::download(entries, totals).await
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

    Purchase::download(entries, totals).await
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

    use super::EXCEL;
    use crate::testing::TestApp;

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
