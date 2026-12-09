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
