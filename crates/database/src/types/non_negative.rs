use derive_more::{Deref, Display};
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Why a quantity is not non-negative.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("the quantity is negative")]
pub struct NonNegativeError;

/// A quantity that is at least zero, such as a price.
#[derive(Debug, Deref, Display, Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, sqlx::Type)]
#[sqlx(transparent, no_pg_array)]
#[cfg_attr(feature = "serde", derive(Serialize), serde(transparent))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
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
        assert_eq!(
            NonNegative::new(PricePerTime::from_euros_per_hour(dec!(-0.01))),
            Err(NonNegativeError)
        );
    }
}
