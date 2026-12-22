//! Accounting books with corrections and exact amounts.

mod excel;

use std::fmt::Display;

use acebau_database::{
    Identity,
    models::{
        BookEntry, Purchase, PurchaseTotals, Receipt, ReceiptTotals,
        VatBox::{Equipment, Other},
        VatStatus::{Excluded, Pending, Retained},
    },
};
pub use excel::Excel;

pub enum BookError {
    FormatLimit,
    Generation,
}

/// A book in display order, with a final row of totals aligned with the amounts.
pub struct Book<Rows> {
    name: &'static str,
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
    const NAME: &'static str;
    const COLUMNS: &'static [&'static str];

    fn cells(&self) -> Vec<String>;
    fn totals(totals: Self::Totals) -> Vec<String>;

    fn book(entries: Vec<BookEntry<Self>>, totals: Self::Totals) -> Book<impl ExactSizeIterator<Item = Vec<String>>> {
        let headings = ["ID", "Écriture", "Date de saisie", "Motif de correction", "Référence"]
            .into_iter()
            .chain(Self::COLUMNS.iter().copied())
            .collect::<Vec<_>>();

        let rows = entries.into_iter().map(|entry| {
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

            metadata.into_iter().chain(entry.record.cells()).collect()
        });

        let amounts = Self::totals(totals);
        let mut totals = vec!["Total".to_owned()];

        totals.resize(headings.len() - amounts.len(), String::new());
        totals.extend(amounts);

        Book {
            name: Self::NAME,
            headings,
            rows,
            totals,
        }
    }
}

impl Ledger for Receipt {
    type Totals = ReceiptTotals;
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
    const NAME: &'static str = "Dépenses";
    const COLUMNS: &'static [&'static str] = &[
        "Règlement",
        "Émission",
        "Fournisseur",
        "Catégorie",
        "Activité (vide si commune)",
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

    fn cells(&self) -> Vec<String> {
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
                Pending => "En attente",
                Excluded => "Exclue",
                Retained => "Retenue",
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
