#[cfg(feature = "utoipa")]
use std::borrow::Cow;

use derive_more::{Deref, Display};
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use thiserror::Error;
#[cfg(feature = "utoipa")]
use utoipa::openapi::{AllOfBuilder, RefOr, schema::Schema};

/// Why a quantity is not non-negative.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("the quantity is negative")]
pub struct NonNegativeError;

/// A quantity that is at least zero.
#[derive(Debug, Deref, Display, Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, sqlx::Type)]
#[sqlx(transparent, no_pg_array)]
#[cfg_attr(feature = "serde", derive(Serialize), serde(transparent))]
pub struct NonNegative<T>(T);

impl<T: PartialOrd + Default> NonNegative<T> {
    pub fn new(quantity: T) -> Result<Self, NonNegativeError> {
        if quantity < T::default() {
            return Err(NonNegativeError);
        }

        Ok(Self(quantity))
    }
}

// Not `#[serde(try_from = "T")]`: a generic `TryFrom<T> for NonNegative<T>` conflicts with the standard library's
// blanket implementation.
#[cfg(feature = "serde")]
impl<'de, T: Deserialize<'de> + PartialOrd + Default> Deserialize<'de> for NonNegative<T> {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Self::new(T::deserialize(deserializer)?).map_err(serde::de::Error::custom)
    }
}

// Described by hand: the derived schema of a generic newtype is its inner type's, without the bound.
#[cfg(feature = "utoipa")]
impl<T: utoipa::ToSchema> utoipa::__dev::ComposeSchema for NonNegative<T> {
    fn compose(generics: Vec<RefOr<Schema>>) -> RefOr<Schema> {
        AllOfBuilder::new()
            .item(generics.into_iter().next().unwrap_or_else(T::schema))
            .description(Some("A quantity that is at least zero."))
            .into()
    }
}

#[cfg(feature = "utoipa")]
impl<T: utoipa::ToSchema> utoipa::ToSchema for NonNegative<T> {
    fn name() -> Cow<'static, str> {
        Cow::Borrowed("NonNegative")
    }

    fn schemas(schemas: &mut Vec<(String, RefOr<Schema>)>) {
        T::schemas(schemas);
    }
}

#[cfg(test)]
mod tests {
    use acebau_unit::PricePerTime;
    use rust_decimal::dec;

    use super::*;

    #[test]
    fn non_negative_quantities_reject_negative_ones() {
        assert_eq!(
            *NonNegative::new(PricePerTime::default()).unwrap(),
            PricePerTime::default()
        );
        assert_eq!(NonNegative::new(PricePerTime::new(dec!(-0.01))), Err(NonNegativeError));
    }
}
