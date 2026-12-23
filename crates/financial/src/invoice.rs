//! Local previews of issued invoices.

mod indy;

use acebau_unit::Decimal;
pub use indy::IndyFormat;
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

/// A format for reading one issued invoice.
pub trait InvoiceFormat {
    /// The document from which the invoice is read.
    type Document;

    /// Returns the printed values for review, or None when the invoice requires manual entry.
    /// Missing details and discrepancies in [Invoice::totals_agree] need review before confirmation.
    fn parse(document: &Self::Document) -> Option<Invoice>;
}

impl Invoice {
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
