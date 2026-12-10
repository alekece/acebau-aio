use thiserror::Error;

/// Why a text is not a unit or a quantity.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ParseError {
    #[error("the quantity does not start with a number")]
    MissingNumber,
    #[error("the number is not an exact decimal")]
    InvalidNumber,
    #[error("the quantity cannot be stored exactly")]
    Inexact,
    #[error("missing unit of {dimension}")]
    MissingUnit { dimension: &'static str },
    #[error("`{symbol}` is not a unit of {dimension}: expected {expected}")]
    UnknownUnit {
        symbol: String,
        dimension: &'static str,
        expected: String,
    },
}
