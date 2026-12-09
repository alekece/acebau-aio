#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Why a quantity is not positive.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("the quantity is not above 0")]
pub struct PositiveError;

/// A quantity that is above zero, such as a machine's power.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, sqlx::Type)]
#[sqlx(transparent, no_pg_array)]
#[cfg_attr(feature = "serde", derive(Serialize), serde(transparent))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct Positive<T>(T);

impl<T: PartialOrd + Default> Positive<T> {
    pub fn new(quantity: T) -> Result<Self, PositiveError> {
        if quantity <= T::default() {
            return Err(PositiveError);
        }

        Ok(Self(quantity))
    }
}

impl<T: Copy> Positive<T> {
    pub fn get(self) -> T {
        self.0
    }
}

// Not `#[serde(try_from = "T")]`, as for `NonNegative`.
#[cfg(feature = "serde")]
impl<'de, T: Deserialize<'de> + PartialOrd + Default> Deserialize<'de> for Positive<T> {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Self::new(T::deserialize(deserializer)?).map_err(serde::de::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use acebau_unit::Power;
    use rust_decimal::dec;

    use super::*;

    #[test]
    fn positive_quantities_reject_zero_and_negative_ones() {
        assert_eq!(
            Positive::new(Power::new(dec!(0.1))).unwrap().get(),
            Power::new(dec!(0.1))
        );

        for watts in [dec!(0), dec!(-1)] {
            assert_eq!(Positive::new(Power::new(watts)), Err(PositiveError));
        }
    }
}
