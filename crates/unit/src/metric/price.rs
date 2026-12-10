use crate::{Decimal, Metric, Unit};

/// An amount of money, excluding VAT, stored in euros.
pub type Price = Metric<PriceUnit>;

/// A unit of money.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum PriceUnit {
    #[default]
    Euro,
}

impl Unit for PriceUnit {
    const NAME: &'static str = "Price";
    const UNITS: &'static [Self] = &[Self::Euro];

    fn factor(self) -> Decimal {
        Decimal::ONE
    }

    fn symbol(self) -> Option<&'static str> {
        Some("€")
    }

    fn largest() -> Self {
        Self::Euro
    }
}

impl Price {
    pub fn from_euros(value: impl Into<Decimal>) -> Self {
        Self::with_unit(value, PriceUnit::Euro)
    }
}
