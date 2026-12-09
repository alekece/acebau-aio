//! The field types that hold only valid values.

mod non_negative;
mod percentage;
mod positive;
mod string;

#[cfg(feature = "serde")]
use serde::Deserialize;

pub use crate::types::{
    non_negative::{NonNegative, NonNegativeError},
    percentage::{Percentage, PercentageError},
    positive::{Positive, PositiveError},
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

/// Deserializes any value as the type's default, so a client cannot set the field.
#[cfg(feature = "serde")]
pub fn deserialize_ignored<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Default,
{
    serde::de::IgnoredAny::deserialize(deserializer)?;

    Ok(T::default())
}
