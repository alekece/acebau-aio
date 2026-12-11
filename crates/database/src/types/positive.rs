#[cfg(feature = "utoipa")]
use std::borrow::Cow;

use derive_more::{Deref, Display};
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use thiserror::Error;
#[cfg(feature = "utoipa")]
use utoipa::openapi::{AllOfBuilder, RefOr, schema::Schema};

/// Why a quantity is not positive.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("the quantity is not above 0")]
pub struct PositiveError;

/// A quantity above zero.
#[derive(Debug, Deref, Display, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, sqlx::Type)]
#[sqlx(transparent, no_pg_array)]
#[cfg_attr(feature = "serde", derive(Serialize), serde(transparent))]
pub struct Positive<T>(T);

impl<T: PartialOrd + Default> Positive<T> {
    pub fn new(quantity: T) -> Result<Self, PositiveError> {
        if quantity <= T::default() {
            return Err(PositiveError);
        }

        Ok(Self(quantity))
    }
}

// Not `#[serde(try_from = "T")]`, as for `NonNegative`.
#[cfg(feature = "serde")]
impl<'de, T: Deserialize<'de> + PartialOrd + Default> Deserialize<'de> for Positive<T> {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Self::new(T::deserialize(deserializer)?).map_err(serde::de::Error::custom)
    }
}

// Described by hand: the derived schema of a generic newtype is its inner type's, without the bound.
#[cfg(feature = "utoipa")]
impl<T: utoipa::ToSchema> utoipa::__dev::ComposeSchema for Positive<T> {
    fn compose(generics: Vec<RefOr<Schema>>) -> RefOr<Schema> {
        AllOfBuilder::new()
            .item(generics.into_iter().next().unwrap_or_else(T::schema))
            .description(Some("A quantity above zero."))
            .into()
    }
}

#[cfg(feature = "utoipa")]
impl<T: utoipa::ToSchema> utoipa::ToSchema for Positive<T> {
    fn name() -> Cow<'static, str> {
        Cow::Borrowed("Positive")
    }

    fn schemas(schemas: &mut Vec<(String, RefOr<Schema>)>) {
        T::schemas(schemas);
    }
}

#[cfg(test)]
mod tests {
    use acebau_unit::Power;
    use rust_decimal::dec;

    use super::*;

    #[test]
    fn positive_quantities_reject_zero_and_negative_ones() {
        assert_eq!(*Positive::new(Power::new(dec!(0.1))).unwrap(), Power::new(dec!(0.1)));

        for watts in [dec!(0), dec!(-1)] {
            assert_eq!(Positive::new(Power::new(watts)), Err(PositiveError));
        }
    }
}
