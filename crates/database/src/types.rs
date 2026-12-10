//! The field types that hold only valid values.

mod code;
mod non_negative;
mod percentage;
mod positive;
mod string;

#[cfg(feature = "serde")]
use serde::Deserialize;

pub use crate::types::{
    code::{Code, CodeError},
    non_negative::{NonNegative, NonNegativeError},
    percentage::{Percentage, PercentageError},
    positive::{Positive, PositiveError},
    string::{NonBlank, NonBlankError},
};

/// A value read from its SQL representation, which is kept exactly and refused when it breaks the value's rules.
pub trait TryFromSql: Sized {
    /// The SQL representation the value is read from.
    type Sql;
    /// Why a representation is refused.
    type Error;

    /// Reads `value` as it is stored. Fails when it breaks one of the value's rules.
    fn try_from_sql(value: Self::Sql) -> Result<Self, Self::Error>;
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
