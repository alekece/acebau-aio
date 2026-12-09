use crate::{Decimal, Metric, Unit};

/// A unit of energy, such as the electricity a machine draws.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum EnergyUnit {
    #[default]
    WattHour,
    KilowattHour,
}

impl Unit for EnergyUnit {
    const NAME: &'static str = "Energy";

    fn factor(self) -> Decimal {
        match self {
            Self::WattHour => Decimal::ONE,
            Self::KilowattHour => Decimal::ONE_THOUSAND,
        }
    }

    fn symbol(self) -> Option<&'static str> {
        Some(match self {
            Self::WattHour => "Wh",
            Self::KilowattHour => "kWh",
        })
    }

    fn largest() -> Self {
        Self::KilowattHour
    }
}

/// An amount of energy, stored in watt-hours.
pub type Energy = Metric<EnergyUnit>;

impl Energy {
    pub fn from_watt_hours(value: impl Into<Decimal>) -> Self {
        Self::with_unit(value, EnergyUnit::WattHour)
    }

    pub fn from_kilowatt_hours(value: impl Into<Decimal>) -> Self {
        Self::with_unit(value, EnergyUnit::KilowattHour)
    }
}
