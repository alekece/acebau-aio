//! Exact quantities and money, each carrying its unit in its type.
//!
//! A quantity holds a [`Decimal`] in the smallest unit of its dimension; a ratio uses the smallest numerator unit
//! over the largest denominator unit. Converting from another unit therefore only multiplies and never loses
//! precision. Each quantity serializes as a decimal string in its own unit, and only deserializes from one.

pub use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

/// Defines a quantity type over a [`Decimal`] in its own unit, with its constructor, accessor and serde format.
macro_rules! quantity {
    ($(#[$meta:meta])* $name:ident) => {
        $(#[$meta])*
        #[derive(Debug, Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
        #[serde(transparent)]
        pub struct $name(#[serde(with = "rust_decimal::serde::str")] Decimal);

        impl $name {
            /// The quantity of `value` in the type's own unit.
            pub const fn new(value: Decimal) -> Self {
                Self(value)
            }

            /// The quantity's value in the type's own unit.
            pub const fn value(self) -> Decimal {
                self.0
            }
        }
    };
}

quantity!(
    /// A dimensionless share, such as a utilization rate: 0.35 for 35 %.
    Fraction
);

quantity!(
    /// A price of energy, in euros per kilowatt-hour.
    PricePerEnergy
);

quantity!(
    /// A price of time, in euros per hour.
    PricePerHour
);

quantity!(
    /// A price over a year, such as yearly fixed costs, in euros per year.
    PricePerYear
);

impl Fraction {
    /// The share of `percent` out of a hundred.
    pub fn from_percent(percent: Decimal) -> Self {
        Self(percent * Decimal::new(1, 2))
    }
}

impl PricePerYear {
    /// The yearly price of `monthly` euros a month.
    pub fn from_monthly(monthly: Decimal) -> Self {
        Self(monthly * Decimal::from(12))
    }
}

#[cfg(test)]
mod tests {
    use rust_decimal::dec;

    use super::*;

    #[test]
    fn monthly_and_yearly_prices_store_the_same_value() {
        assert_eq!(PricePerYear::from_monthly(dec!(450)), PricePerYear::new(dec!(5400)));
        assert_eq!(PricePerYear::from_monthly(dec!(0.1)).value(), dec!(1.2));
    }

    #[test]
    fn percentages_convert_exactly() {
        assert_eq!(Fraction::from_percent(dec!(35)), Fraction::new(dec!(0.35)));
        assert_eq!(
            Fraction::from_percent(dec!(33.3333333333)).value(),
            dec!(0.333333333333)
        );
    }

    #[test]
    fn quantities_serialize_as_exact_decimal_strings() {
        let price = PricePerEnergy::new(dec!(0.1));

        assert_eq!(serde_json::to_string(&price).unwrap(), r#""0.1""#);
        assert_eq!(serde_json::from_str::<PricePerEnergy>(r#""0.1""#).unwrap(), price);
        assert!(serde_json::from_str::<PricePerEnergy>("0.1").is_err());
    }
}
