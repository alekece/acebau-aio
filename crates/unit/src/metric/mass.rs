use crate::{Decimal, Metric, Unit};

/// A mass, stored in grams.
pub type Mass = Metric<MassUnit>;

/// A unit of mass.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum MassUnit {
    #[default]
    Gram,
    Kilogram,
}

impl Unit for MassUnit {
    const NAME: &'static str = "Mass";
    const UNITS: &'static [Self] = &[Self::Gram, Self::Kilogram];

    fn factor(self) -> Decimal {
        match self {
            Self::Gram => Decimal::ONE,
            Self::Kilogram => Decimal::ONE_THOUSAND,
        }
    }

    fn symbol(self) -> Option<&'static str> {
        Some(match self {
            Self::Gram => "g",
            Self::Kilogram => "kg",
        })
    }

    fn largest() -> Self {
        Self::Kilogram
    }
}

impl Mass {
    pub fn from_grams(value: impl Into<Decimal>) -> Self {
        Self::with_unit(value, MassUnit::Gram)
    }

    pub fn from_kilograms(value: impl Into<Decimal>) -> Self {
        Self::with_unit(value, MassUnit::Kilogram)
    }
}
