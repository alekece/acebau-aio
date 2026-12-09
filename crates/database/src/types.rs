//! The field types that hold only valid values.

mod error;
mod non_negative;
mod percentage;
mod string;

#[cfg(feature = "serde")]
use serde::Deserialize;

pub use crate::types::{error::ValueError, non_negative::NonNegative, percentage::Percentage, string::NonBlank};

/// Deserializes a present field as its non-null value.
#[cfg(feature = "serde")]
pub fn deserialize_present<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    T::deserialize(deserializer).map(Some)
}
