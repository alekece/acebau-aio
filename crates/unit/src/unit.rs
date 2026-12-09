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
