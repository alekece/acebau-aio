//! Accounting books with corrections and exact amounts.

mod xlsx;

use std::fmt::Display;

use acebau_database::{
    Identity, Selection,
    models::{
        Purchase, PurchaseTotals, Receipt, ReceiptTotals,
        VatBox::{Equipment, Other},
        VatStatus::{Excluded, Pending, Retained},
    },
    types::NonNegative,
    views::BookEntry,
};
use acebau_unit::WidePrice;
use axum::{body::Body, response::Response};
use thiserror::Error;
use tokio::task::spawn_blocking;
use xlsx::Xlsx;

use self::BookError::{FormatLimit, Generation};
use crate::{export::ExportSlot, file::Download, language::Language, response::ErrorResponse};

pub type ExportFormat = Xlsx;

#[derive(Debug, Error)]
pub enum BookError {
    #[error("the book exceeds the format's row or text limit")]
    FormatLimit,
    #[error("the book could not be prepared")]
    Generation,
}

/// The language shared by a book's title, file name, headings and status labels.
pub struct Ledger {
    language: Language,
}

/// A book in display order, with a final row of totals aligned with the amounts.
pub struct Book<Rows> {
    name: &'static str,
    filename: &'static str,
    headings: Vec<&'static str>,
    rows: Rows,
    totals: Vec<String>,
}

/// A downloadable representation that preserves every cell as literal text.
pub trait BookFormat {
    const EXTENSION: &'static str;
    const MEDIA_TYPE: &'static str;

    /// Encodes the complete book. Fails if a row or cell exceeds the format's limits
    /// or the book cannot be prepared.
    fn encode(book: Book<impl ExactSizeIterator<Item = Vec<String>>>) -> Result<Vec<u8>, BookError>;
}

/// The columns specific to one kind of entry, after the common correction and invoice details.
pub trait BookLayout<E> {
    /// The amounts summed across all matching entries.
    type Totals;

    /// The title of the book.
    fn title(&self) -> &'static str;

    /// The download name without its extension.
    fn filename(&self) -> &'static str;

    /// The headings in display order, with amounts last.
    fn columns(&self) -> Vec<&'static str>;

    /// One value per heading, preserving the original wording of recorded values.
    fn cells(&self, entry: &E) -> Vec<String>;

    /// The exact totals in the same order as the amount columns.
    fn totals(&self, totals: Self::Totals) -> Vec<Option<NonNegative<WidePrice>>>;
}

impl Ledger {
    pub fn new(language: Language) -> Self {
        Self { language }
    }

    /// The matching entries in their original order, followed by their totals.
    pub fn book<E: Identity>(
        self,
        selection: Selection<BookEntry<E>, <Self as BookLayout<E>>::Totals>,
    ) -> Book<impl ExactSizeIterator<Item = Vec<String>>>
    where
        Self: BookLayout<E>,
        E::Id: Display,
    {
        let name = self.title();
        let filename = self.filename();
        let amounts = self.totals(selection.summary);

        let mut headings = vec![
            "ID",
            self.language.text("Entry ID", "Écriture"),
            self.language.text("Recorded on", "Date de saisie"),
            self.language.text("Correction reason", "Motif de correction"),
            self.language.text("Reference", "Référence"),
        ];

        headings.extend(self.columns());

        let rows = selection.rows.into_iter().map(move |entry| {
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

            metadata.into_iter().chain(self.cells(&entry.record)).collect()
        });

        let mut totals = vec!["Total".to_owned()];

        totals.resize(headings.len() - amounts.len(), String::new());
        totals.extend(
            amounts
                .into_iter()
                .map(|value| value.map(|v| v.to_string()).unwrap_or_default()),
        );

        Book {
            name,
            filename,
            headings,
            rows,
            totals,
        }
    }
}

impl<Rows: ExactSizeIterator<Item = Vec<String>> + Send + 'static> Book<Rows> {
    pub async fn download<F: BookFormat>(
        self,
        download: Download,
        slot: ExportSlot,
    ) -> Result<Response, ErrorResponse> {
        let filename = format!("{}.{}", self.filename, F::EXTENSION);

        let bytes = spawn_blocking(move || {
            let _slot = slot;

            F::encode(self)
        })
        .await
        .map_err(|_| ErrorResponse::unavailable())?
        .map_err(|error| match error {
            FormatLimit => ErrorResponse::invalid_input().with_context(error.to_string()),
            Generation => ErrorResponse::unavailable(),
        })?;

        download.file(&filename, F::MEDIA_TYPE, Body::from(bytes)).await
    }
}

impl BookLayout<Receipt> for Ledger {
    type Totals = ReceiptTotals;

    fn title(&self) -> &'static str {
        self.language.text("Receipts", "Recettes")
    }

    fn filename(&self) -> &'static str {
        self.language.text("receipts", "recettes")
    }

    fn columns(&self) -> Vec<&'static str> {
        vec![
            self.language.text("Collection date", "Encaissement"),
            self.language.text("Issue date", "Émission"),
            self.language.text("VAT date", "Date de TVA"),
            self.language.text("Customer", "Client"),
            self.language.text("Origin", "Origine"),
            "Nature",
            self.language.text("Activity", "Activité"),
            self.language.text("Payment method", "Paiement"),
            self.language.text("Net (€)", "HT (€)"),
            self.language.text("VAT (€)", "TVA (€)"),
            self.language.text("Gross (€)", "TTC (€)"),
        ]
    }

    fn cells(&self, receipt: &Receipt) -> Vec<String> {
        vec![
            receipt.collection_date.to_string(),
            receipt.issue_date.map(|d| d.to_string()).unwrap_or_default(),
            receipt.vat_date.map(|d| d.to_string()).unwrap_or_default(),
            receipt.customer.to_string(),
            receipt.origin.to_string(),
            receipt.nature.to_string(),
            receipt.activity.to_string(),
            receipt.payment_method.to_string(),
            receipt.net.value().to_string(),
            receipt.vat.value().to_string(),
            receipt.gross.value().to_string(),
        ]
    }

    fn totals(&self, totals: ReceiptTotals) -> Vec<Option<NonNegative<WidePrice>>> {
        vec![Some(totals.net), Some(totals.vat), Some(totals.gross)]
    }
}

impl BookLayout<Purchase> for Ledger {
    type Totals = PurchaseTotals;

    fn title(&self) -> &'static str {
        self.language.text("Purchases", "Dépenses")
    }

    fn filename(&self) -> &'static str {
        self.language.text("purchases", "depenses")
    }

    fn columns(&self) -> Vec<&'static str> {
        vec![
            self.language.text("Payment date", "Règlement"),
            self.language.text("Issue date", "Émission"),
            self.language.text("Supplier", "Fournisseur"),
            self.language.text("Category", "Catégorie"),
            self.language
                .text("Activity (blank if shared)", "Activité (vide si commune)"),
            self.language.text("Payment method", "Paiement"),
            self.language.text("Business share", "Part professionnelle"),
            self.language.text("Supporting note", "Justification"),
            self.language.text("VAT status", "Statut TVA"),
            self.language.text("VAT box", "Case"),
            self.language.text("Original period", "Période initiale"),
            self.language.text("Deduction month", "Déduction"),
            self.language.text("Catch-up reason", "Motif de rattrapage"),
            self.language.text("Net (€)", "HT (€)"),
            self.language.text("VAT (€)", "TVA (€)"),
            self.language.text("Other taxes (€)", "Autres taxes (€)"),
            self.language.text("Gross (€)", "TTC (€)"),
            self.language.text("Retained VAT (€)", "TVA retenue (€)"),
        ]
    }

    fn cells(&self, purchase: &Purchase) -> Vec<String> {
        let payment = &purchase.payment;

        vec![
            payment.payment_date.to_string(),
            payment.issue_date.map(|d| d.to_string()).unwrap_or_default(),
            payment.supplier.to_string(),
            payment.category.as_ref().map(ToString::to_string).unwrap_or_default(),
            payment.activity.as_ref().map(ToString::to_string).unwrap_or_default(),
            payment.payment_method.to_string(),
            payment.professional_share.to_string(),
            payment
                .supporting_note
                .as_ref()
                .map(ToString::to_string)
                .unwrap_or_default(),
            match purchase.review_status {
                Pending => self.language.text("Pending", "En attente"),
                Excluded => self.language.text("Excluded", "Exclue"),
                Retained => self.language.text("Retained", "Retenue"),
            }
            .to_owned(),
            match payment.vat_box {
                None => "",
                Some(Equipment) => "19",
                Some(Other) => "20",
            }
            .to_owned(),
            payment.original_month.map(|d| d.to_string()).unwrap_or_default(),
            payment.deduction_month.map(|d| d.to_string()).unwrap_or_default(),
            payment
                .catch_up_reason
                .as_ref()
                .map(ToString::to_string)
                .unwrap_or_default(),
            payment.net.map(|v| v.value().to_string()).unwrap_or_default(),
            payment.vat.map(|v| v.value().to_string()).unwrap_or_default(),
            payment.other_taxes.value().to_string(),
            payment.gross.value().to_string(),
            purchase.proposed_vat.value().to_string(),
        ]
    }

    fn totals(&self, totals: PurchaseTotals) -> Vec<Option<NonNegative<WidePrice>>> {
        vec![
            totals.net,
            totals.vat,
            Some(totals.other_taxes),
            Some(totals.gross),
            Some(totals.retained_vat),
        ]
    }
}
