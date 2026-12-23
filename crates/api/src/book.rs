//! Accounting books with corrections and exact amounts.

mod excel;

use std::fmt::Display;

use acebau_database::{
    Identity,
    models::{
        Purchase, PurchaseTotals, Receipt, ReceiptTotals,
        VatBox::{Equipment, Other},
        VatStatus::{Excluded, Pending, Retained},
    },
    views::BookEntry,
};
use axum::{body::Body, response::Response};
use excel::Excel;
use tokio::task::spawn_blocking;

use self::BookError::{FormatLimit, Generation};
use crate::{
    export::{ExportLanguage, ExportSlot},
    file::Download,
    response::ErrorResponse,
};

pub type ExportFormat = Excel;

pub enum BookError {
    FormatLimit,
    Generation,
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

    fn encode(book: Book<impl ExactSizeIterator<Item = Vec<String>>>) -> Result<Vec<u8>, BookError>;
}

pub trait Ledger: Identity + Sized
where
    Self::Id: Display,
{
    type Totals;
    fn title(language: ExportLanguage) -> &'static str;
    fn filename(language: ExportLanguage) -> &'static str;
    fn columns(language: ExportLanguage) -> Vec<&'static str>;
    fn cells(&self, language: ExportLanguage) -> Vec<String>;
    fn totals(totals: Self::Totals) -> Vec<String>;

    fn book(
        entries: Vec<BookEntry<Self>>,
        totals: Self::Totals,
        language: ExportLanguage,
    ) -> Book<impl ExactSizeIterator<Item = Vec<String>>> {
        let mut headings = vec![
            "ID",
            language.text("Entry ID", "Écriture"),
            language.text("Recorded on", "Date de saisie"),
            language.text("Correction reason", "Motif de correction"),
            language.text("Reference", "Référence"),
        ];

        headings.extend(Self::columns(language));

        let rows = entries.into_iter().map(move |entry| {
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

            metadata.into_iter().chain(entry.record.cells(language)).collect()
        });

        let amounts = Self::totals(totals);
        let mut totals = vec!["Total".to_owned()];

        totals.resize(headings.len() - amounts.len(), String::new());
        totals.extend(amounts);

        Book {
            name: Self::title(language),
            filename: Self::filename(language),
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
            FormatLimit => {
                ErrorResponse::invalid_input().with_context("the book exceeds the format's row or text limit")
            }
            Generation => ErrorResponse::unavailable(),
        })?;

        download.file(&filename, F::MEDIA_TYPE, Body::from(bytes)).await
    }
}

impl Ledger for Receipt {
    type Totals = ReceiptTotals;

    fn title(language: ExportLanguage) -> &'static str {
        language.text("Receipts", "Recettes")
    }

    fn filename(language: ExportLanguage) -> &'static str {
        language.text("receipts", "recettes")
    }

    fn columns(language: ExportLanguage) -> Vec<&'static str> {
        vec![
            language.text("Collection date", "Encaissement"),
            language.text("Issue date", "Émission"),
            language.text("VAT date", "Date de TVA"),
            language.text("Customer", "Client"),
            language.text("Origin", "Origine"),
            "Nature",
            language.text("Activity", "Activité"),
            language.text("Payment method", "Paiement"),
            language.text("Net (€)", "HT (€)"),
            language.text("VAT (€)", "TVA (€)"),
            language.text("Gross (€)", "TTC (€)"),
        ]
    }

    fn cells(&self, _language: ExportLanguage) -> Vec<String> {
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

    fn title(language: ExportLanguage) -> &'static str {
        language.text("Purchases", "Dépenses")
    }

    fn filename(language: ExportLanguage) -> &'static str {
        language.text("purchases", "depenses")
    }

    fn columns(language: ExportLanguage) -> Vec<&'static str> {
        vec![
            language.text("Payment date", "Règlement"),
            language.text("Issue date", "Émission"),
            language.text("Supplier", "Fournisseur"),
            language.text("Category", "Catégorie"),
            language.text("Activity (blank if shared)", "Activité (vide si commune)"),
            language.text("Payment method", "Paiement"),
            language.text("Business share", "Part professionnelle"),
            language.text("Supporting note", "Justification"),
            language.text("VAT status", "Statut TVA"),
            language.text("VAT box", "Case"),
            language.text("Original period", "Période initiale"),
            language.text("Deduction month", "Déduction"),
            language.text("Catch-up reason", "Motif de rattrapage"),
            language.text("Net (€)", "HT (€)"),
            language.text("VAT (€)", "TVA (€)"),
            language.text("Other taxes (€)", "Autres taxes (€)"),
            language.text("Gross (€)", "TTC (€)"),
            language.text("Retained VAT (€)", "TVA retenue (€)"),
        ]
    }

    fn cells(&self, language: ExportLanguage) -> Vec<String> {
        let payment = &self.payment;

        vec![
            payment.payment_date.to_string(),
            payment.issue_date.to_string(),
            payment.supplier.to_string(),
            payment.category.to_string(),
            payment.activity.as_ref().map(ToString::to_string).unwrap_or_default(),
            payment.payment_method.to_string(),
            payment.professional_share.to_string(),
            payment
                .supporting_note
                .as_ref()
                .map(ToString::to_string)
                .unwrap_or_default(),
            match payment.vat_status {
                Pending => language.text("Pending", "En attente"),
                Excluded => language.text("Excluded", "Exclue"),
                Retained => language.text("Retained", "Retenue"),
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
