//! The field types that hold only valid values.

mod email;
mod non_negative;
mod percentage;
mod phone_number;
mod positive;
mod string;

#[cfg(feature = "serde")]
use serde::Deserialize;

pub use crate::types::{
    email::{Email, EmailError},
    non_negative::{NonNegative, NonNegativeError},
    percentage::{Percentage, PercentageError},
    phone_number::{PhoneNumber, PhoneNumberError},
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
