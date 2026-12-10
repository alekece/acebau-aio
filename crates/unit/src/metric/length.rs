use crate::{Decimal, Metric, Unit};

/// A length, stored in micrometres.
pub type Length = Metric<LengthUnit>;

/// A unit of length.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum LengthUnit {
    #[default]
    Micrometre,
    Millimetre,
}

impl Unit for LengthUnit {
    const NAME: &'static str = "Length";
    const UNITS: &'static [Self] = &[Self::Micrometre, Self::Millimetre];

    fn factor(self) -> Decimal {
        match self {
            Self::Micrometre => Decimal::ONE,
            Self::Millimetre => Decimal::ONE_THOUSAND,
        }
    }

    fn symbol(self) -> Option<&'static str> {
        Some(match self {
            Self::Micrometre => "µm",
            Self::Millimetre => "mm",
        })
    }

    fn largest() -> Self {
        Self::Millimetre
    }
}

impl Length {
    pub fn from_micrometres(value: impl Into<Decimal>) -> Self {
        Self::with_unit(value, LengthUnit::Micrometre)
    }

    pub fn from_millimetres(value: impl Into<Decimal>) -> Self {
        Self::with_unit(value, LengthUnit::Millimetre)
    }
}
