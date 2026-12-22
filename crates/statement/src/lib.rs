//! Local, all-or-nothing bank statement previews.

mod pdf;
mod revolut_pro;

pub use revolut_pro::RevolutProFrEur;
use rust_decimal::Decimal;
use time::Date;

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    #[error("unsupported or incomplete bank statement")]
    Unsupported,
    #[error("rejected transaction at {0:?}")]
    Rejected(Source),
    #[error("inconsistent running balance at {0:?}")]
    Balance(Source),
    #[error("inconsistent statement totals for the section starting on page {page}")]
    Totals { page: usize },
}

/// One-based physical page and transaction row on that page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Source {
    pub page: usize,
    pub row: usize,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Movement {
    pub source: Source,
    pub date: Date,
    pub description: String,
    /// Credits are positive and debits negative.
    pub amount: Decimal,
    pub balance: Decimal,
}

/// A separately paginated section of a statement file.
#[derive(Debug, PartialEq, Eq)]
pub struct Statement {
    pub iban: String,
    pub currency: &'static str,
    pub start: Date,
    pub end: Date,
    pub opening: Decimal,
    pub closing: Decimal,
    pub incoming: Decimal,
    pub outgoing: Decimal,
    pub movements: Vec<Movement>,
}

/// A bank statement format that can be read locally.
pub trait StatementFormat {
    /// Returns every reconciled section in file order, preserving distinct movements
    /// and their source references. An unsupported or incomplete file, a rejected
    /// row or a balance or totals mismatch fails the whole preview.
    fn read(bytes: &[u8]) -> Result<Vec<Statement>, Error>;
}
