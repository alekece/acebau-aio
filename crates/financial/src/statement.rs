mod account;
mod error;
mod revolut;

pub use account::{AccountError, CurrencyCode, Iban};
use acebau_unit::Decimal;
use derive_more::Display;
pub use error::Error;
pub use revolut::RevolutFormat;
use time::Date;

/// One-based physical page and transaction row on that page.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Display)]
#[display("page {page}, row {row}")]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct Source {
    pub page: usize,
    pub row: usize,
}

/// One change to the account balance, in the statement currency.
#[derive(Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct Movement {
    pub source: Source,
    pub date: Date,
    pub description: String,
    /// Credits are positive and debits negative.
    #[cfg_attr(feature = "utoipa", schema(value_type = String))]
    pub amount: Decimal,
    /// Fee already included in the signed amount, when shown separately.
    #[cfg_attr(feature = "utoipa", schema(value_type = Option<String>))]
    pub fee: Option<Decimal>,
    /// Account balance immediately after the movement.
    #[cfg_attr(feature = "utoipa", schema(value_type = String))]
    pub balance: Decimal,
}

/// A single account and period, with movements in statement order.
/// Incoming and outgoing totals include fees as reported in the account summary.
#[derive(Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct Statement {
    pub bank_name: String,
    /// The bank identifier printed on the statement, when present.
    pub bic: Option<String>,
    pub iban: Iban,
    pub currency: CurrencyCode,
    pub start: Date,
    pub end: Date,
    #[cfg_attr(feature = "utoipa", schema(value_type = String))]
    pub opening: Decimal,
    #[cfg_attr(feature = "utoipa", schema(value_type = String))]
    pub closing: Decimal,
    #[cfg_attr(feature = "utoipa", schema(value_type = String))]
    pub incoming: Decimal,
    #[cfg_attr(feature = "utoipa", schema(value_type = String))]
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
