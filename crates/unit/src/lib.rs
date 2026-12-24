//! Exact quantities and money, each carrying its unit in its type.
//!
//! A [`Metric`] is a quantity of one dimension and a [`Ratio`] a rate of one dimension per another, each in a
//! [`Unit`] of its dimensions. Conversions give the exact result or fail with an [`InexactError`], never rounding
//! nor panicking.
//!
//! A quantity is stored in its dimension's smallest unit, and a ratio in its numerator's smallest unit per its
//! denominator's largest unit (€/kWh, €/h, €/year). With the `serde` feature, a quantity is written as an exact
//! decimal string in those units and only read from one.
//!
//! As text, a quantity is a number followed by its unit's symbols, such as `5 s` or `450 €/mo`, and keeps the units
//! it was read in.
//!
//! A calculation chaining several operations runs on [`Exact`] values, which never round, and carries its result
//! to ten decimal places only when a decimal cannot hold it exactly.

mod error;
mod exact;
mod metric;
mod ratio;
mod rational;
mod unit;
mod wide_decimal;

pub use rust_decimal::Decimal;

pub use crate::{
    error::ParseError,
    exact::Exact,
    metric::{
        DataSize, DataSizeUnit, Energy, EnergyUnit, Length, LengthUnit, Mass, MassUnit, Metric, Period, PeriodUnit,
        Power, PowerUnit, Price, PriceUnit, Scalar, ScalarUnit, Time, TimeUnit,
    },
    ratio::Ratio,
    rational::InexactError,
    unit::Unit,
    wide_decimal::WideDecimal,
};

/// An amount in euros that can exceed the range or precision of a single [`Price`].
pub type WidePrice = WideDecimal<Price>;
/// A unitless number that can exceed the range or precision of a [`Scalar`].
pub type WideScalar = WideDecimal<Scalar>;

/// A price of energy, stored in €/kWh.
pub type PricePerEnergy = Ratio<PriceUnit, EnergyUnit>;
/// A price of working time, stored in €/h.
pub type PricePerTime = Ratio<PriceUnit, TimeUnit>;
/// A working time per calendar period, stored in s/year.
pub type TimePerPeriod = Ratio<TimeUnit, PeriodUnit>;
/// A recurring price, stored in €/year.
pub type PricePerPeriod = Ratio<PriceUnit, PeriodUnit>;
/// A price of matter, stored in €/kg.
pub type PricePerMass = Ratio<PriceUnit, MassUnit>;
