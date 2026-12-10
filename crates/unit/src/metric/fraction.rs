use crate::{Decimal, Metric, Unit};

/// A dimensionless share of a whole: 0.35 for 35 %.
pub type Fraction = Metric<FractionUnit>;

/// The unit of a dimensionless share of a whole.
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
