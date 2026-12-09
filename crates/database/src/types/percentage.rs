use acebau_unit::{Decimal, Fraction};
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
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, sqlx::Type)]
#[sqlx(transparent, no_pg_array)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(try_from = "Fraction"))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct Percentage(Fraction);

impl Percentage {
    pub fn new(share: Fraction) -> Result<Self, PercentageError> {
        if share < Fraction::default() || share > Fraction::new(Decimal::ONE) {
            return Err(PercentageError::OutOfBounds);
        }

        Ok(Self(share))
    }

    pub fn get(self) -> Fraction {
        self.0
    }
}

impl TryFrom<Fraction> for Percentage {
    type Error = PercentageError;

    fn try_from(share: Fraction) -> Result<Self, Self::Error> {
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
                Percentage::new(Fraction::new(share)).unwrap().get(),
                Fraction::new(share)
            );
        }

        assert_eq!(
            Percentage::new(Fraction::new(dec!(-0.001))),
            Err(PercentageError::OutOfBounds)
        );
        assert_eq!(
            Percentage::new(Fraction::new(dec!(1.01))),
            Err(PercentageError::OutOfBounds)
        );
    }
}
