use acebau_unit::{Decimal, Scalar};
use derive_more::{Deref, Display};
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Why a share is not a percentage.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum PercentageError {
    #[error("the share is outside 0 to 1")]
    OutOfBounds,
}

/// A share between 0 and 1 inclusive: 0.35 for 35 %.
#[derive(Debug, Deref, Display, Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, sqlx::Type)]
#[sqlx(transparent, no_pg_array)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(try_from = "Scalar"))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct Percentage(Scalar);

impl Percentage {
    pub fn new(share: Scalar) -> Result<Self, PercentageError> {
        if share < Scalar::default() || share > Scalar::from_number(Decimal::ONE) {
            return Err(PercentageError::OutOfBounds);
        }

        Ok(Self(share))
    }
}

impl TryFrom<Scalar> for Percentage {
    type Error = PercentageError;

    fn try_from(share: Scalar) -> Result<Self, Self::Error> {
        Self::new(share)
    }
}

#[cfg(test)]
mod tests {
    use rust_decimal::dec;

    use super::*;

    #[test]
    fn percentages_are_between_0_and_1_inclusive() {
        for share in [dec!(0), dec!(0.001), dec!(1)] {
            assert_eq!(
                *Percentage::new(Scalar::from_number(share)).unwrap(),
                Scalar::from_number(share)
            );
        }

        assert_eq!(
            Percentage::new(Scalar::from_number(dec!(-0.001))),
            Err(PercentageError::OutOfBounds)
        );
        assert_eq!(
            Percentage::new(Scalar::from_number(dec!(1.01))),
            Err(PercentageError::OutOfBounds)
        );
    }
}
