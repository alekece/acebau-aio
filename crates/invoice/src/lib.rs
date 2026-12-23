//! Local previews of issued invoices.

mod indy;

use acebau_pdf::{Pdf, PdfOptions};
use acebau_unit::Decimal;
use time::Date;

/// The application that issued the invoice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Indy,
}

/// Printed values for review, in euros. Missing details need manual entry.
/// Neither an issue date nor a due date indicates a collection.
#[derive(Debug, PartialEq, Eq)]
pub struct Invoice {
    pub source: Source,
    pub reference: Option<String>,
    pub customer: Option<String>,
    pub issued: Option<Date>,
    pub due: Option<Date>,
    pub lines: Vec<Line>,
    /// Sum before the invoice-level discount, excluding VAT.
    pub subtotal: Decimal,
    /// Signed adjustment excluding VAT, when printed.
    pub discount: Option<Decimal>,
    /// After the discount, excluding VAT.
    pub net: Decimal,
    pub vat: Decimal,
    /// Total including VAT.
    pub total: Decimal,
}

/// One printed line before any invoice-level discount, excluding VAT.
#[derive(Debug, PartialEq, Eq)]
pub struct Line {
    pub description: String,
    pub quantity: Decimal,
    pub unit_price: Decimal,
    /// Share of the taxable amount, e.g. 0.2 for 20 %.
    pub vat_rate: Decimal,
    pub total: Decimal,
}

impl Invoice {
    /// Reads an Indy text PDF with one page of items and totals on that page or the next.
    /// Returns None for manual entry if the document, table or amounts cannot be read.
    /// Check [Self::totals_agree] before accepting the printed figures.
    pub fn preview(bytes: &[u8]) -> Option<Self> {
        let options = PdfOptions {
            max_pages: 2,
            ..PdfOptions::default()
        };
        let pdf = Pdf::load_with_options(bytes, options).ok()?;

        Self::from_indy(&pdf)
    }

    /// Whether the printed line totals, discount, net, VAT and grand total add up.
    pub fn totals_agree(&self) -> bool {
        self.lines
            .iter()
            .try_fold(Decimal::ZERO, |sum, line| sum.checked_add(line.total))
            == Some(self.subtotal)
            && self.subtotal.checked_add(self.discount.unwrap_or_default()) == Some(self.net)
            && self.net.checked_add(self.vat) == Some(self.total)
    }
}
