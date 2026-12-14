use crate::{Decimal, Metric, Unit};

/// An exact number without unit, such as a share of a whole (0.35 for 35 %) or an amount counted in an item's own
/// unit (10 for a roll of 10 m of a material counted in metres).
pub type Fraction = Metric<FractionUnit>;

/// The unit of an exact number without unit.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct FractionUnit;

impl Unit for FractionUnit {
    const NAME: &'static str = "Fraction";
    const UNITS: &'static [Self] = &[Self];

    fn factor(self) -> Decimal {
        Decimal::ONE
    }

    fn symbol(self) -> Option<&'static str> {
        None
    }

    fn largest() -> Self {
        Self
    }
}
