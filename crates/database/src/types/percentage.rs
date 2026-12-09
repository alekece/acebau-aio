use acebau_unit::{Decimal, Fraction};
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use crate::types::ValueError;

/// A share between 0 and 1 inclusive: 0.35 for 35 %.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, sqlx::Type)]
#[sqlx(transparent, no_pg_array)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(try_from = "Fraction"))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct Percentage(Fraction);

impl Percentage {
    pub fn new(share: Fraction) -> Result<Self, ValueError> {
        if share < Fraction::default() || share > Fraction::new(Decimal::ONE) {
            return Err(ValueError::OutOfRange);
        }

        Ok(Self(share))
    }

    pub fn get(self) -> Fraction {
        self.0
    }
}

impl TryFrom<Fraction> for Percentage {
    type Error = ValueError;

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

        for share in [dec!(-0.001), dec!(1.01)] {
            assert_eq!(Percentage::new(Fraction::new(share)), Err(ValueError::OutOfRange));
        }
    }
}
