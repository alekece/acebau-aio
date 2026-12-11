use std::str::FromStr;

use acebau_unit::{Decimal, Fraction};
use derive_more::Display;

use crate::types::SettingError;

/// The share of its machine model's average lifetime from which a machine shows as ageing, above 0 and at most 1: 0.8
/// for 80 %. Read from and written as the exact decimal it holds, such as `0.8`.
#[derive(Debug, Display, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, sqlx::Type)]
#[display("{}", _0.value())]
#[sqlx(transparent, no_pg_array)]
#[cfg_attr(
    feature = "serde",
    derive(serde_with::DeserializeFromStr, serde_with::SerializeDisplay)
)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct LifetimeWarning(Fraction);

impl LifetimeWarning {
    pub fn new(share: Fraction) -> Result<Self, SettingError> {
        if share <= Fraction::default() || share > Fraction::new(Decimal::ONE) {
            return Err(SettingError::OutOfRange);
        }

        Ok(Self(share))
    }

    pub fn get(self) -> Fraction {
        self.0
    }
}

impl FromStr for LifetimeWarning {
    type Err = SettingError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let share = Decimal::from_str_exact(text.trim()).map_err(|_| SettingError::NotADecimal)?;

        Self::new(Fraction::new(share))
    }
}
