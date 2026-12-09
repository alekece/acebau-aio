//! The field types that hold only valid values.

mod non_negative;
mod percentage;
mod string;

#[cfg(feature = "serde")]
use serde::Deserialize;
use thiserror::Error;

pub use crate::types::{non_negative::NonNegative, percentage::Percentage, string::NonBlank};

/// Why a value was rejected.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum ValueError {
    #[error("the text is blank")]
    Blank,
    #[error("the text contains a NUL character")]
    Nul,
    #[error("the value is out of its range")]
    OutOfRange,
}

/// Deserializes a present field as its non-null value.
#[cfg(feature = "serde")]
pub fn deserialize_present<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    T::deserialize(deserializer).map(Some)
}
