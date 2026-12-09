use std::str::FromStr;

use acebau_unit::{Decimal, Fraction};
use derive_more::Display;
use thiserror::Error;

/// Why a setting cannot be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum SettingError {
    #[error("the setting is not an exact decimal number")]
    NotADecimal,
    #[error("the setting is out of its range")]
    OutOfRange,
}

/// The settings every machine's figures are calculated with.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct MachineSettings {
    pub overhead_factor: OverheadFactor,
    pub lifetime_warning: LifetimeWarning,
}

/// What multiplies a machine's electricity and amortization for unexpected expenses: 1.3 for 30 % more. At least 1;
/// 1.3 by default. Read from and written as the exact decimal it holds, such as `1.3`.
#[derive(Debug, Display, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(
    feature = "serde",
    derive(serde_with::DeserializeFromStr, serde_with::SerializeDisplay)
)]
pub struct OverheadFactor(Decimal);

impl OverheadFactor {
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

impl Default for OverheadFactor {
    fn default() -> Self {
        Self(Decimal::new(13, 1))
    }
}

impl FromStr for OverheadFactor {
    type Err = SettingError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let factor = Decimal::from_str_exact(text.trim()).map_err(|_| SettingError::NotADecimal)?;

        Self::new(factor)
    }
}

/// The share of its machine model's average lifetime from which a machine shows as ageing, above 0 and at most 1: 0.8 for 80 %, the
/// default. Read from and written as the exact decimal it holds, such as `0.8`.
#[derive(Debug, Display, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[display("{}", _0.value())]
#[cfg_attr(
    feature = "serde",
    derive(serde_with::DeserializeFromStr, serde_with::SerializeDisplay)
)]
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

impl Default for LifetimeWarning {
    fn default() -> Self {
        Self(Fraction::new(Decimal::new(8, 1)))
    }
}

impl FromStr for LifetimeWarning {
    type Err = SettingError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let share = Decimal::from_str_exact(text.trim()).map_err(|_| SettingError::NotADecimal)?;

        Self::new(Fraction::new(share))
    }
}

#[cfg(test)]
mod tests {
    use rust_decimal::dec;

    use super::*;

    #[test]
    fn settings_default_to_an_overhead_of_1_3_and_a_warning_from_80_percent() {
        assert_eq!(OverheadFactor::default().get(), dec!(1.3));
        assert_eq!(LifetimeWarning::default().get(), Fraction::new(dec!(0.8)));
        assert_eq!(OverheadFactor::default().to_string(), "1.3");
        assert_eq!(LifetimeWarning::default().to_string(), "0.8");
    }

    #[test]
    fn settings_parse_only_exact_decimals_within_their_bounds() {
        assert_eq!("1".parse::<OverheadFactor>().unwrap().get(), dec!(1));
        assert_eq!("1".parse::<LifetimeWarning>().unwrap().get(), Fraction::new(1));
        assert_eq!("0.99".parse::<OverheadFactor>(), Err(SettingError::OutOfRange));
        assert_eq!("0".parse::<LifetimeWarning>(), Err(SettingError::OutOfRange));
        assert_eq!("1.01".parse::<LifetimeWarning>(), Err(SettingError::OutOfRange));

        for invalid in ["", "high", "1.00000000000000000000000000001"] {
            assert_eq!(
                invalid.parse::<OverheadFactor>(),
                Err(SettingError::NotADecimal),
                "{invalid}"
            );
        }
    }
}
