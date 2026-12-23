mod revolut;

use acebau_unit::Decimal;
use derive_more::Display;
pub use revolut::RevolutFormat;
use time::Date;

use crate::Error;

/// One-based physical page and transaction row on that page.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Display)]
#[display("page {page}, row {row}")]
pub struct Source {
    pub page: usize,
    pub row: usize,
}

/// One change to the account balance, in the statement currency.
#[derive(Debug, PartialEq, Eq)]
pub struct Movement {
    pub source: Source,
    pub date: Date,
    pub description: String,
    /// Credits are positive and debits negative.
    pub amount: Decimal,
    /// Fee already included in the signed amount, when shown separately.
    pub fee: Option<Decimal>,
    /// Account balance immediately after the movement.
    pub balance: Decimal,
}

/// A single account and period, with movements in statement order.
/// Incoming and outgoing totals include fees as reported in the account summary.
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
    /// The document from which the statement is read.
    type Document;

    /// Returns every reconciled section in document order, preserving distinct
    /// movements and their source references. An unsupported or incomplete
    /// statement, a rejected row or a balance or totals mismatch fails the whole preview.
    fn parse(document: &Self::Document) -> Result<Vec<Statement>, Error>;
}
