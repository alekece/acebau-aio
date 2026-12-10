use crate::{Decimal, Metric, Unit};

/// A power, stored in watts.
pub type Power = Metric<PowerUnit>;

/// A unit of power.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum PowerUnit {
    #[default]
    Watt,
    Kilowatt,
}

impl Unit for PowerUnit {
    const NAME: &'static str = "Power";
    const UNITS: &'static [Self] = &[Self::Watt, Self::Kilowatt];

    fn factor(self) -> Decimal {
        match self {
            Self::Watt => Decimal::ONE,
            Self::Kilowatt => Decimal::ONE_THOUSAND,
        }
    }

    fn symbol(self) -> Option<&'static str> {
        Some(match self {
            Self::Watt => "W",
            Self::Kilowatt => "kW",
        })
    }

    fn largest() -> Self {
        Self::Kilowatt
    }
}

impl Power {
    pub fn from_watts(value: impl Into<Decimal>) -> Self {
        Self::with_unit(value, PowerUnit::Watt)
    }

    pub fn from_kilowatts(value: impl Into<Decimal>) -> Self {
        Self::with_unit(value, PowerUnit::Kilowatt)
    }
}
