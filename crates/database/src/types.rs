//! The field types that hold only valid values.

mod code;
mod non_negative;
mod percentage;
mod positive;
mod sql;
mod string;

#[cfg(feature = "serde")]
use serde::Deserialize;

pub use crate::types::{
    code::{Code, CodeError},
    non_negative::{NonNegative, NonNegativeError},
    percentage::{Percentage, PercentageError},
    positive::{Positive, PositiveError},
    sql::TryFromSql,
    string::{NonBlank, NonBlankError},
};

/// Deserializes a present field as its non-null value.
#[cfg(feature = "serde")]
pub fn deserialize_present<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    T::deserialize(deserializer).map(Some)
}
