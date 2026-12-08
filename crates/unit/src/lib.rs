//! Exact quantities and money, each carrying its unit in its type.
//!
//! A [`Metric`] is a quantity of one dimension and a [`Ratio`] a rate of one dimension per another, each in a unit
//! of its dimensions. Units are enums deriving [`Unit`](derive@Unit), and converting between them multiplies or
//! divides a [`Decimal`] by whole factors, so no value goes through floating point. Conversions and arithmetic
//! give the exact result or fail with an [`InexactError`], never rounding nor panicking.
//!
//! A quantity is stored in its dimension's smallest unit, and a ratio in its numerator's smallest unit per its
//! denominator's largest unit (€/kWh, €/h, €/year), so converting an input to them only multiplies. With the
//! `serde` feature, a quantity is written as an exact decimal string in those units and only read from one.
//!
//! A calculation chaining several operations, such as a cost, runs on [`Exact`] values, which never round, and
//! carries its result to ten decimal places only when a decimal cannot hold it exactly.

extern crate self as acebau_unit;

mod calculation;
mod exact;
mod metric;
mod ratio;
#[cfg(any(feature = "serde", feature = "utoipa"))]
mod storage;
mod unit;

pub use acebau_unit_derive::Unit;
pub use rust_decimal::Decimal;

pub use crate::{calculation::Exact, exact::InexactError, metric::Metric, ratio::Ratio, unit::Unit};

/// Money, excluding VAT.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Unit)]
pub enum PriceUnit {
    #[default]
    #[unit(symbol = "€", factor = 1)]
    Euro,
}

/// Energy, such as the electricity a machine draws.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Unit)]
pub enum EnergyUnit {
    #[default]
    #[unit(symbol = "Wh", factor = 1)]
    WattHour,
    #[unit(symbol = "kWh", factor = 1000)]
    KilowattHour,
}

/// Power, such as the electricity a machine draws while it prints.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Unit)]
pub enum PowerUnit {
    #[default]
    #[unit(symbol = "W", factor = 1)]
    Watt,
    #[unit(symbol = "kW", factor = 1000)]
    Kilowatt,
}

/// Working time, such as the hours a person spends on a piece or a machine prints.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Unit)]
pub enum TimeUnit {
    #[default]
    #[unit(symbol = "h", factor = 1)]
    Hour,
}

/// Length, such as the diameter of a nozzle.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Unit)]
pub enum LengthUnit {
    #[default]
    #[unit(symbol = "µm", factor = 1)]
    Micrometre,
    #[unit(symbol = "mm", factor = 1000)]
    Millimetre,
}

/// Calendar periods, over which recurring costs such as rent are paid.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Unit)]
pub enum PeriodUnit {
    #[default]
    #[unit(symbol = "month", factor = 1)]
    Month,
    #[unit(symbol = "year", factor = 12)]
    Year,
}

/// A dimensionless share of a whole: 0.35 for 35 %.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Unit)]
pub struct FractionUnit;

pub type Price = Metric<PriceUnit>;
pub type Energy = Metric<EnergyUnit>;
pub type Power = Metric<PowerUnit>;
pub type Length = Metric<LengthUnit>;
pub type Time = Metric<TimeUnit>;
pub type Period = Metric<PeriodUnit>;
pub type Fraction = Metric<FractionUnit>;

/// A price of energy, stored in €/kWh.
pub type PricePerEnergy = Ratio<PriceUnit, EnergyUnit>;
/// A price of working time, stored in €/h.
pub type PricePerTime = Ratio<PriceUnit, TimeUnit>;
/// A working time per calendar period, such as the hours a machine prints in a year, stored in h/year.
pub type TimePerPeriod = Ratio<TimeUnit, PeriodUnit>;
/// A recurring price, stored in €/year.
pub type PricePerPeriod = Ratio<PriceUnit, PeriodUnit>;

#[cfg(all(test, feature = "serde"))]
mod tests {
    use rust_decimal::dec;

    use super::*;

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

    #[test]
    fn quantities_only_deserialize_from_exact_decimal_strings() {
        for json in ["0.1", r#""cheap""#, r#""1.00000000000000000000000000001""#] {
            assert!(serde_json::from_str::<PricePerEnergy>(json).is_err(), "{json}");
        }
    }
}
