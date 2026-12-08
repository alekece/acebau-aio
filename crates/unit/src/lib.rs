//! Exact quantities and money, each carrying its unit in its type.
//!
//! A [`Metric`] is a quantity of one dimension and a [`Ratio`] a rate of one dimension per another, each in a unit
//! of its dimensions. Units are enums implementing [`Unit`], and converting between them multiplies or
//! divides a [`Decimal`] by whole factors, so no value goes through floating point. Conversions and arithmetic
//! give the exact result or fail with an [`InexactError`], never rounding nor panicking.
//!
//! A quantity is stored in its dimension's smallest unit, and a ratio in its numerator's smallest unit per its
//! denominator's largest unit (€/kWh, €/h, €/year), so converting an input to them only multiplies. With the
//! `serde` feature, a quantity is written as an exact decimal string in those units and only read from one.
//!
//! A calculation chaining several operations, such as a cost, runs on [`Exact`] values, which never round, and
//! carries its result to ten decimal places only when a decimal cannot hold it exactly.

mod calculation;
mod exact;
mod metric;
mod ratio;
mod unit;

pub use rust_decimal::Decimal;

pub use crate::{
    calculation::Exact,
    exact::InexactError,
    metric::{
        Energy, EnergyUnit, Fraction, FractionUnit, Length, LengthUnit, Metric, Period, PeriodUnit, Power, PowerUnit,
        Price, PriceUnit, Time, TimeUnit,
    },
    ratio::Ratio,
    unit::Unit,
};

/// A price of energy, stored in €/kWh.
pub type PricePerEnergy = Ratio<PriceUnit, EnergyUnit>;
/// A price of working time, stored in €/h.
pub type PricePerTime = Ratio<PriceUnit, TimeUnit>;
/// A working time per calendar period, such as the hours a machine prints in a year, stored in h/year.
pub type TimePerPeriod = Ratio<TimeUnit, PeriodUnit>;
/// A recurring price, stored in €/year.
pub type PricePerPeriod = Ratio<PriceUnit, PeriodUnit>;

#[cfg(test)]
mod tests {
    #[cfg(feature = "serde")]
    use rust_decimal::dec;

    use super::*;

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

    #[cfg(feature = "serde")]
    #[test]
    fn quantities_serialize_as_exact_decimal_strings_in_their_storage_units() {
        let monthly = PricePerPeriod::with_units(dec!(450.50), PriceUnit::Euro, PeriodUnit::Month);

        assert_eq!(serde_json::to_string(&monthly).unwrap(), r#""5406""#);
        assert!(
            serde_json::to_string(&PricePerPeriod::with_units(
                dec!(7.0000000000000000000000000001),
                PriceUnit::Euro,
                PeriodUnit::Month
            ))
            .is_err()
        );
        assert_eq!(
            serde_json::to_string(&Energy::from_kilowatt_hours(2)).unwrap(),
            r#""2000""#
        );
        assert_eq!(serde_json::to_string(&Fraction::new(dec!(0.35))).unwrap(), r#""0.35""#);
        assert_eq!(
            serde_json::from_str::<PricePerEnergy>(r#""0.1""#).unwrap(),
            PricePerEnergy::new(dec!(0.1))
        );
    }

    #[cfg(feature = "serde")]
    #[test]
    fn quantities_only_deserialize_from_exact_decimal_strings() {
        for json in ["0.1", r#""cheap""#, r#""1.00000000000000000000000000001""#] {
            assert!(serde_json::from_str::<PricePerEnergy>(json).is_err(), "{json}");
        }
    }
}
