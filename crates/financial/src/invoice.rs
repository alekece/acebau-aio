//! Local previews of issued invoices.

mod indy;

use acebau_unit::Decimal;
pub use indy::IndyFormat;
use time::Date;

use crate::pdf::Pdf;

/// The application that issued the invoice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema), schema(as = InvoiceSource))]
pub enum Source {
    Indy,
}

/// Printed values for review, in euros. Missing details need manual entry.
/// Neither an issue date nor a due date indicates a collection.
#[derive(Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema), schema(as = PrintedInvoice))]
pub struct Invoice {
    pub source: Source,
    pub reference: Option<String>,
    pub customer: Option<String>,
    pub issued: Option<Date>,
    pub due: Option<Date>,
    pub lines: Vec<Line>,
    /// Sum before the invoice-level discount, excluding VAT.
    #[cfg_attr(feature = "utoipa", schema(value_type = String))]
    pub subtotal: Decimal,
    /// Signed adjustment excluding VAT, when printed.
    #[cfg_attr(feature = "utoipa", schema(value_type = Option<String>))]
    pub discount: Option<Decimal>,
    /// After the discount, excluding VAT.
    #[cfg_attr(feature = "utoipa", schema(value_type = String))]
    pub net: Decimal,
    #[cfg_attr(feature = "utoipa", schema(value_type = String))]
    pub vat: Decimal,
    /// Total including VAT.
    #[cfg_attr(feature = "utoipa", schema(value_type = String))]
    pub total: Decimal,
}

/// One printed line before any invoice-level discount, excluding VAT.
#[derive(Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema), schema(as = PrintedInvoiceLine))]
pub struct Line {
    pub description: String,
    #[cfg_attr(feature = "utoipa", schema(value_type = String))]
    pub quantity: Decimal,
    #[cfg_attr(feature = "utoipa", schema(value_type = String))]
    pub unit_price: Decimal,
    /// Share of the taxable amount, e.g. 0.2 for 20 %.
    #[cfg_attr(feature = "utoipa", schema(value_type = String))]
    pub vat_rate: Decimal,
    #[cfg_attr(feature = "utoipa", schema(value_type = String))]
    pub total: Decimal,
}

/// A format for reading one issued invoice.
pub trait InvoiceFormat {
    /// The document from which the invoice is read.
    type Document;

    /// Returns the printed values for review, or None when the invoice requires manual entry.
    /// Missing details and discrepancies in [Invoice::totals_agree] need review before confirmation.
    fn parse(document: &Self::Document) -> Option<Invoice>;
}

impl Invoice {
    /// Reads the printed details of a supported invoice, or returns None when it needs manual entry.
    pub fn from_pdf(pdf: &Pdf) -> Option<Self> {
        IndyFormat::parse(pdf)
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
