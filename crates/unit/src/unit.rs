use std::fmt;

use crate::Decimal;

/// A unit of measurement of one dimension, such as the kilowatt-hour for energy.
///
/// The default unit is the dimension's smallest, with the factor 1, in which a [`Metric`](crate::Metric) is
/// stored; a [`Ratio`](crate::Ratio) is stored over its denominator's [largest](Unit::largest) unit. Converting an
/// input to either therefore only multiplies.
pub trait Unit: Copy + Default + PartialEq + fmt::Debug {
    /// The dimension's name, such as `Energy`.
    const NAME: &'static str;

    /// How many of the smallest unit make one of this unit.
    fn factor(self) -> Decimal;

    /// The unit's symbol, such as `kWh`; absent for a dimensionless quantity.
    fn symbol(self) -> Option<&'static str>;

    /// The dimension's largest unit.
    fn largest() -> Self;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{EnergyUnit, FractionUnit, LengthUnit, PeriodUnit, PowerUnit, PriceUnit, TimeUnit};

    /// Checks that `units`, all of a dimension's, have the smallest as default and the largest as `largest()`.
    fn assert_scale<U: Unit>(units: &[U]) {
        let largest = units.iter().map(|unit| unit.factor()).max();

        assert_eq!(U::default().factor(), Decimal::ONE, "{}", U::NAME);
        assert!(units.iter().all(|unit| unit.factor() >= Decimal::ONE), "{}", U::NAME);
        assert_eq!(Some(U::largest().factor()), largest, "{}", U::NAME);
    }

    #[test]
    fn every_dimension_stores_in_its_smallest_unit_and_divides_by_its_largest() {
        assert_scale(&[PriceUnit::Euro]);
        assert_scale(&[EnergyUnit::WattHour, EnergyUnit::KilowattHour]);
        assert_scale(&[PowerUnit::Watt, PowerUnit::Kilowatt]);
        assert_scale(&[LengthUnit::Micrometre, LengthUnit::Millimetre]);
        assert_scale(&[TimeUnit::Hour]);
        assert_scale(&[PeriodUnit::Month, PeriodUnit::Year]);
        assert_scale(&[FractionUnit]);
    }
}
