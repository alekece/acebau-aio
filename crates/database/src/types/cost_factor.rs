use std::str::FromStr;

use acebau_unit::Decimal;
use derive_more::Display;

use crate::types::SettingError;

/// What multiplies a cost to cover what it leaves out, such as filament lost while printing or unexpected expenses:
/// 1.3 for 30 % more. At least 1. Read from and written as the exact decimal it holds, such as `1.3`.
#[derive(Debug, Display, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, sqlx::Type)]
#[sqlx(transparent, no_pg_array)]
#[cfg_attr(
    feature = "serde",
    derive(serde_with::DeserializeFromStr, serde_with::SerializeDisplay)
)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema), schema(value_type = acebau_unit::Fraction))]
pub struct CostFactor(Decimal);

impl CostFactor {
    pub fn new(factor: Decimal) -> Result<Self, SettingError> {
        if factor < Decimal::ONE {
            return Err(SettingError::OutOfRange);
        }

        Ok(Self(factor))
    }

    pub fn get(self) -> Decimal {
        self.0
    }
}

impl FromStr for CostFactor {
    type Err = SettingError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let factor = Decimal::from_str_exact(text.trim()).map_err(|_| SettingError::NotADecimal)?;

        Self::new(factor)
    }
}
