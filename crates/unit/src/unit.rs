use std::fmt;

use crate::{Decimal, ParseError};

/// A unit of measurement of one dimension, such as the kilowatt-hour for energy.
///
/// The default unit is the dimension's smallest, with the factor 1, in which a [`Metric`](crate::Metric) is
/// stored; a [`Ratio`](crate::Ratio) is stored over its denominator's [largest](Unit::largest) unit.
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
    fn largest() -> Self {
        Self::UNITS
            .iter()
            .copied()
            .max_by_key(|unit| unit.factor())
            .unwrap_or_default()
    }

    /// The unit written `symbol`, the empty string standing for the unit without symbol.
    fn parse(symbol: &str) -> Result<Self, ParseError> {
        let symbol = symbol.trim();

        if let Some(unit) = Self::UNITS
            .iter()
            .copied()
            .find(|unit| unit.symbol().unwrap_or_default() == symbol)
        {
            return Ok(unit);
        }

        if symbol.is_empty() {
            return Err(ParseError::MissingUnit { dimension: Self::NAME });
        }

        let symbols: Vec<_> = Self::UNITS.iter().filter_map(|unit| unit.symbol()).collect();

        let expected = match symbols.as_slice() {
            [] => "no unit".to_owned(),
            symbols => format!("one of {}", symbols.join(", ")),
        };

        Err(ParseError::UnknownUnit {
            symbol: symbol.to_owned(),
            dimension: Self::NAME,
            expected,
        })
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;
    use crate::{
        DataSizeUnit, EnergyUnit, LengthUnit, MassUnit, PeriodUnit, PowerUnit, PriceUnit, ScalarUnit, TimeUnit,
    };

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
        assert_scale::<MassUnit>();
        assert_scale::<TimeUnit>();
        assert_scale::<PeriodUnit>();
        assert_scale::<ScalarUnit>();
        assert_scale::<DataSizeUnit>();
    }
}
