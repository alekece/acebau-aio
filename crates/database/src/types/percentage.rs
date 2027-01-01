use std::str::FromStr;

use acebau_unit::{Decimal, Scalar};
use derive_more::{Deref, Display};
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Why a share is not a percentage.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum PercentageError {
    #[error("the share is not an exact decimal")]
    InvalidNumber,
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

impl FromStr for Percentage {
    type Err = PercentageError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let value = Decimal::from_str_exact(text).map_err(|_| PercentageError::InvalidNumber)?;

        Self::new(Scalar::from_number(value))
    }
}

impl TryFrom<Scalar> for Percentage {
    type Error = PercentageError;

    fn try_from(share: Scalar) -> Result<Self, Self::Error> {
        Self::new(share)
    }
}

/// A whole percentage from 0 to 100 inclusive.
#[derive(Debug, Display, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, sqlx::Type)]
#[sqlx(transparent, no_pg_array)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(try_from = "i16"))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema), schema(value_type = i16, minimum = 0, maximum = 100))]
pub struct WholePercentage(i16);

impl TryFrom<i16> for WholePercentage {
    type Error = &'static str;

    fn try_from(value: i16) -> Result<Self, Self::Error> {
        if !(0..=100).contains(&value) {
            return Err("a whole percentage must be between 0 and 100");
        }

        Ok(Self(value))
    }
}

#[cfg(test)]
mod tests {
    use rust_decimal::dec;

    use super::*;

    #[test]
    fn reported_shares_keep_their_scale_and_bounds() {
        assert_eq!("0.50".parse::<Percentage>().unwrap().to_string(), "0.50");

        for invalid in ["-0.1", "1.01", "Unknown", "0.00000000000000000000000000001"] {
            assert!(invalid.parse::<Percentage>().is_err());
        }
    }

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
