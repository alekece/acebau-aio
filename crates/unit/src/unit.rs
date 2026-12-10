use std::fmt;

use num_rational::BigRational;

use crate::{Decimal, rational::ToRational};

/// A unit of measurement of one dimension, such as the kilowatt-hour for energy.
///
/// The default unit is the one a [`Metric`](crate::Metric) is stored in, and a [`Ratio`](crate::Ratio) is stored
/// over its denominator's [largest](Unit::largest) unit.
pub trait Unit: Copy + Default + PartialEq + fmt::Debug + 'static {
    /// The dimension's name, such as `Energy`.
    const NAME: &'static str;

    /// Every unit of the dimension.
    const UNITS: &'static [Self];

    /// How many of the smallest unit make one of this unit.
    fn factor(self) -> Decimal;

    /// The unit's symbol, such as `kWh`; absent for a dimensionless quantity.
    fn symbol(self) -> Option<&'static str>;

    /// The dimension's largest unit.
    fn largest() -> Self;

    /// The unit written `symbol`, the empty string standing for the unit without symbol.
    fn from_symbol(symbol: &str) -> Option<Self> {
        Self::UNITS
            .iter()
            .copied()
            .find(|unit| unit.symbol().unwrap_or_default() == symbol)
    }
}

/// The exact conversion from a unit to the unit a dimension is stored in.
///
/// Time, for example, counts factors in milliseconds but stores hours, so one second is `1/3600` stored units.
/// The rational keeps this conversion exact even though a decimal cannot represent `1/3600 h`.
pub(crate) trait StoredUnitConversion: Unit {
    /// How many stored units make one of this unit.
    fn stored_units_per_unit(self) -> BigRational {
        self.factor().to_rational() / Self::default().factor().to_rational()
    }
}

impl<U: Unit> StoredUnitConversion for U {}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;
    use crate::{EnergyUnit, FractionUnit, LengthUnit, PeriodUnit, PowerUnit, PriceUnit, TimeUnit};

    /// Checks that a dimension's factors count its smallest unit, that `largest()` is its largest, and that every
    /// unit has its own symbol.
    fn assert_scale<U: Unit>() {
        let factors = U::UNITS.iter().map(|unit| unit.factor());
        let symbols: HashSet<_> = U::UNITS.iter().map(|unit| unit.symbol()).collect();

        assert_eq!(factors.clone().min(), Some(Decimal::ONE), "{}", U::NAME);
        assert_eq!(factors.max(), Some(U::largest().factor()), "{}", U::NAME);
        assert_eq!(symbols.len(), U::UNITS.len(), "{}", U::NAME);
    }

    #[test]
    fn every_dimension_counts_its_smallest_unit_and_divides_by_its_largest() {
        assert_scale::<PriceUnit>();
        assert_scale::<EnergyUnit>();
        assert_scale::<PowerUnit>();
        assert_scale::<LengthUnit>();
        assert_scale::<TimeUnit>();
        assert_scale::<PeriodUnit>();
        assert_scale::<FractionUnit>();
    }
}
