use crate::{Decimal, Metric, Unit};

/// An exact decimal number without unit and with no bound of its own, such as 0.35 for a share of 35 %, 1.5 for a
/// machine used past its lifetime, or 10 for an amount counted in an item's own unit.
pub type Scalar = Metric<ScalarUnit>;

/// The unit of a [`Scalar`]: none.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ScalarUnit;

impl Unit for ScalarUnit {
    const NAME: &'static str = "Scalar";
    const UNITS: &'static [Self] = &[Self];

    fn factor(self) -> Decimal {
        Decimal::ONE
    }

    fn symbol(self) -> Option<&'static str> {
        None
    }
}

impl Scalar {
    pub fn from_number(value: impl Into<Decimal>) -> Self {
        Self::with_unit(value, ScalarUnit)
    }
}
