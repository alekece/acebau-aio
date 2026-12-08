use std::{fmt, str::FromStr};

use acebau_unit::{Decimal, Fraction};
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use crate::ValueError;

/// The settings the figures of every machine are calculated with, the same for all of them.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct MachineSettings {
    pub overhead_factor: OverheadFactor,
    pub lifetime_warning: LifetimeWarning,
}

/// What multiplies a machine's electricity and amortization for unexpected expenses: 1.3 for 30 % more. At least
/// 1; 1.3 by default.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[cfg_attr(
    feature = "serde",
    derive(Serialize, Deserialize),
    serde(try_from = "String", into = "String")
)]
pub struct OverheadFactor(Decimal);

impl OverheadFactor {
    pub fn new(factor: Decimal) -> Result<Self, ValueError> {
        if factor < Decimal::ONE {
            return Err(ValueError::OverheadBelowOne);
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

/// The share of its model's lifetime from which a machine shows as ageing, above 0 and at most 1: 0.8 for 80 %, the
/// default.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[cfg_attr(
    feature = "serde",
    derive(Serialize, Deserialize),
    serde(try_from = "String", into = "String")
)]
pub struct LifetimeWarning(Fraction);

impl LifetimeWarning {
    pub fn new(share: Fraction) -> Result<Self, ValueError> {
        if share <= Fraction::default() || share > Fraction::new(Decimal::ONE) {
            return Err(ValueError::LifetimeWarningOutOfRange);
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

/// Reads and writes a setting as the exact decimal it holds, such as `1.3`, as a configuration file or a command line
/// gives it.
macro_rules! decimal_setting_impls {
    ($($setting:ident: $wrap:expr, $value:expr;)+) => {
        $(
            impl FromStr for $setting {
                type Err = ValueError;

                fn from_str(text: &str) -> Result<Self, Self::Err> {
                    let value = Decimal::from_str_exact(text.trim()).map_err(|_| ValueError::NotADecimal)?;

                    Self::new($wrap(value))
                }
            }

            impl TryFrom<String> for $setting {
                type Error = ValueError;

                fn try_from(text: String) -> Result<Self, Self::Error> {
                    text.parse()
                }
            }

            impl From<$setting> for String {
                fn from(setting: $setting) -> Self {
                    setting.to_string()
                }
            }

            impl fmt::Display for $setting {
                fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                    fmt::Display::fmt(&$value(self), formatter)
                }
            }
        )+
    };
}

decimal_setting_impls! {
    OverheadFactor: |value| value, |setting: &OverheadFactor| setting.0;
    LifetimeWarning: Fraction::new, |setting: &LifetimeWarning| setting.0.value();
}

#[cfg(test)]
mod tests {
    use rust_decimal::dec;

    use super::*;

    #[test]
    fn settings_default_to_an_overhead_of_1_3_and_a_warning_from_80_percent() {
        assert_eq!(MachineSettings::default().overhead_factor.get(), dec!(1.3));
        assert_eq!(
            MachineSettings::default().lifetime_warning.get(),
            Fraction::new(dec!(0.8))
        );
        assert_eq!(OverheadFactor::default().to_string(), "1.3");
        assert_eq!(LifetimeWarning::default().to_string(), "0.8");
    }

    #[test]
    fn settings_parse_only_exact_decimals_within_their_bounds() {
        assert_eq!("1".parse::<OverheadFactor>().unwrap().get(), dec!(1));
        assert_eq!("1".parse::<LifetimeWarning>().unwrap().get(), Fraction::new(1));
        assert_eq!("0.99".parse::<OverheadFactor>(), Err(ValueError::OverheadBelowOne));
        assert_eq!(
            "0".parse::<LifetimeWarning>(),
            Err(ValueError::LifetimeWarningOutOfRange)
        );
        assert_eq!(
            "1.01".parse::<LifetimeWarning>(),
            Err(ValueError::LifetimeWarningOutOfRange)
        );

        for invalid in ["", "high", "1.00000000000000000000000000001"] {
            assert_eq!(
                invalid.parse::<OverheadFactor>(),
                Err(ValueError::NotADecimal),
                "{invalid}"
            );
        }
    }
}
