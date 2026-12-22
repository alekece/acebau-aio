//! Local, all-or-nothing bank statement previews.

mod format;
mod pdf;

use std::fmt::{self, Display, Formatter};

use rust_decimal::Decimal;
use time::Date;

pub use crate::format::{RevolutProFrEur, StatementFormat};

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    #[error("unsupported or incomplete bank statement")]
    Unsupported,
    #[error("rejected transaction at {0}")]
    Rejected(Source),
    #[error("inconsistent running balance at {0}")]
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

impl Display for Source {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        write!(formatter, "page {}, row {}", self.page, self.row)
    }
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
