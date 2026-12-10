use thiserror::Error;

/// Why a text is not a unit or a quantity.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ParseError {
    #[error("`{0}` does not start with a number")]
    MissingNumber(String),
    #[error("`{0}` is not an exact decimal number")]
    InvalidNumber(String),
    #[error("`{0}` cannot be stored exactly")]
    Inexact(String),
    #[error("`{text}` has no unit of {dimension}")]
    MissingUnit { text: String, dimension: &'static str },
    #[error("`{symbol}` is not a unit of {dimension} in `{text}`: expected {expected}")]
    UnknownUnit {
        text: String,
        symbol: String,
        dimension: &'static str,
        expected: String,
    },
}

impl ParseError {
    /// The same error about `text`, the whole text parsed, when it names one.
    pub(crate) fn in_text(self, text: &str) -> Self {
        let text = text.trim().to_owned();

        match self {
            Self::MissingNumber(_) => Self::MissingNumber(text),
            Self::InvalidNumber(_) => Self::InvalidNumber(text),
            Self::Inexact(_) => Self::Inexact(text),
            Self::MissingUnit { dimension, .. } => Self::MissingUnit { text, dimension },
            Self::UnknownUnit {
                symbol,
                dimension,
                expected,
                ..
            } => Self::UnknownUnit {
                text,
                symbol,
                dimension,
                expected,
            },
        }
    }
}
