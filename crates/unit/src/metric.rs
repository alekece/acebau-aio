mod energy;
mod fraction;
mod length;
mod period;
mod power;
mod price;
mod time;

use std::{cmp::Ordering, fmt, str::FromStr};

use num_rational::BigRational;

pub use self::{
    energy::{Energy, EnergyUnit},
    fraction::{Fraction, FractionUnit},
    length::{Length, LengthUnit},
    period::{Period, PeriodUnit},
    power::{Power, PowerUnit},
    price::{Price, PriceUnit},
    time::{Time, TimeUnit},
};
use crate::{
    Decimal, ParseError, Unit,
    rational::{InexactError, ToDecimal, ToRational},
};

/// An exact quantity of a dimension, such as 450 € or 2 kWh, in one of its units.
///
/// Two metrics compare by the quantity they hold, whatever their units: 1 kWh equals 1000 Wh. A metric is stored,
/// serialized and described in its dimension's smallest unit. Converting and computing either give the exact result
/// or fail with an [`InexactError`], never rounding.
#[derive(Debug, Default, Clone, Copy)]
pub struct Metric<U: Unit> {
    value: Decimal,
    unit: U,
}

impl<U: Unit> Metric<U> {
    /// A quantity of `value` in the dimension's smallest unit, the one it is stored in.
    pub fn new(value: impl Into<Decimal>) -> Self {
        Self::with_unit(value, U::default())
    }

    /// A quantity of `value` in `unit`.
    pub fn with_unit(value: impl Into<Decimal>, unit: U) -> Self {
        Self {
            value: value.into(),
            unit,
        }
    }

    /// The value in the metric's own unit.
    pub fn value(self) -> Decimal {
        self.value
    }

    pub fn unit(self) -> U {
        self.unit
    }

    /// The same quantity in `unit`, unless a decimal cannot hold it exactly.
    pub fn convert_to(self, unit: U) -> Result<Self, InexactError> {
        if unit == self.unit {
            return Ok(self);
        }

        let value = (self.exact() / unit.factor().to_rational()).to_decimal()?;

        Ok(Self::with_unit(value, unit))
    }

    /// The same quantity in the dimension's smallest unit, unless it is too large for a decimal.
    pub fn canonicalize(self) -> Result<Self, InexactError> {
        self.convert_to(U::default())
    }

    /// The sum, in the dimension's smallest unit.
    pub fn checked_add(self, other: Self) -> Result<Self, InexactError> {
        (self.exact() + other.exact()).to_decimal().map(Self::new)
    }

    /// The difference, in the dimension's smallest unit.
    pub fn checked_sub(self, other: Self) -> Result<Self, InexactError> {
        (self.exact() - other.exact()).to_decimal().map(Self::new)
    }

    /// The quantity `factor` times, in the metric's own unit.
    pub fn checked_mul(self, factor: Decimal) -> Result<Self, InexactError> {
        let value = (self.value.to_rational() * factor.to_rational()).to_decimal()?;

        Ok(Self::with_unit(value, self.unit))
    }

    /// The quantity divided by `divisor`, in the metric's own unit.
    pub fn checked_div(self, divisor: Decimal) -> Result<Self, InexactError> {
        if divisor.is_zero() {
            return Err(InexactError);
        }

        let value = (self.value.to_rational() / divisor.to_rational()).to_decimal()?;

        Ok(Self::with_unit(value, self.unit))
    }

    /// The exact quantity in the dimension's smallest unit.
    pub(crate) fn exact(self) -> BigRational {
        self.value.to_rational() * self.unit.factor().to_rational()
    }
}

impl<U: Unit> PartialEq for Metric<U> {
    fn eq(&self, other: &Self) -> bool {
        self.exact() == other.exact()
    }
}

impl<U: Unit> Eq for Metric<U> {}

impl<U: Unit> PartialOrd for Metric<U> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl<U: Unit> Ord for Metric<U> {
    fn cmp(&self, other: &Self) -> Ordering {
        self.exact().cmp(&other.exact())
    }
}

/// The value followed by the unit's symbol, such as `2.5 h`.
impl<U: Unit> fmt::Display for Metric<U> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.unit.symbol() {
            Some(symbol) => write!(formatter, "{} {symbol}", self.value),
            None => write!(formatter, "{}", self.value),
        }
    }
}

/// A number followed by the symbol of one of the dimension's units, such as `2.5 h` or `5s`, in that unit.
impl<U: Unit> FromStr for Metric<U> {
    type Err = ParseError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let text = text.trim();

        let number_end = text
            .find(|character: char| !(character.is_ascii_digit() || matches!(character, '.' | '-' | '+')))
            .unwrap_or(text.len());

        let (number, symbol) = text.split_at(number_end);

        if number.is_empty() {
            return Err(ParseError::MissingNumber(text.to_owned()));
        }

        let value = Decimal::from_str_exact(number).map_err(|_| ParseError::InvalidNumber(text.to_owned()))?;
        let metric = Self::with_unit(value, U::parse(symbol).map_err(|error| error.in_text(text))?);

        metric
            .canonicalize()
            .map_err(|_| ParseError::Inexact(text.to_owned()))?;

        Ok(metric)
    }
}

/// Every quantity, a metric or a ratio, is written as an exact decimal string of its value in its storage units.
#[cfg(feature = "serde")]
pub(crate) mod serde {
    use ::serde::{Deserialize, Deserializer, Serialize, Serializer, de, ser};

    use super::*;

    impl<U: Unit> Serialize for Metric<U> {
        fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
            let metric = self.canonicalize().map_err(ser::Error::custom)?;

            serializer.collect_str(&metric.value)
        }
    }

    impl<'de, U: Unit> Deserialize<'de> for Metric<U> {
        fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
            deserialize_decimal(deserializer).map(Self::new)
        }
    }

    /// Reads a decimal string, rejecting one that a [`Decimal`] cannot hold exactly.
    pub(crate) fn deserialize_decimal<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Decimal, D::Error> {
        let value = String::deserialize(deserializer)?;

        Decimal::from_str_exact(&value).map_err(de::Error::custom)
    }
}

#[cfg(feature = "sqlx")]
mod sqlx {
    use ::sqlx::{Database, Decode, Encode, Type, encode::IsNull, error::BoxDynError};

    use super::*;

    impl<U: Unit, DB: Database> Type<DB> for Metric<U>
    where
        Decimal: Type<DB>,
    {
        fn type_info() -> DB::TypeInfo {
            <Decimal as Type<DB>>::type_info()
        }

        fn compatible(type_info: &DB::TypeInfo) -> bool {
            <Decimal as Type<DB>>::compatible(type_info)
        }
    }

    impl<'q, U: Unit, DB: Database> Encode<'q, DB> for Metric<U>
    where
        Decimal: Encode<'q, DB>,
    {
        fn encode_by_ref(&self, buffer: &mut DB::ArgumentBuffer) -> Result<IsNull, BoxDynError> {
            <Decimal as Encode<'q, DB>>::encode_by_ref(&self.canonicalize()?.value, buffer)
        }
    }

    impl<'r, U: Unit, DB: Database> Decode<'r, DB> for Metric<U>
    where
        Decimal: Decode<'r, DB>,
    {
        fn decode(value: DB::ValueRef<'r>) -> Result<Self, BoxDynError> {
            <Decimal as Decode<'r, DB>>::decode(value).map(Self::new)
        }
    }
}

#[cfg(feature = "utoipa")]
pub(crate) mod utoipa {
    use std::borrow::Cow;

    use ::utoipa::{
        PartialSchema, ToSchema,
        openapi::{
            ObjectBuilder, RefOr, SchemaFormat,
            schema::{Schema, Type},
        },
    };

    use super::*;

    impl<U: Unit> PartialSchema for Metric<U> {
        fn schema() -> RefOr<Schema> {
            decimal_schema(U::default().symbol())
        }
    }

    impl<U: Unit> ToSchema for Metric<U> {
        fn name() -> Cow<'static, str> {
            Cow::Borrowed(U::NAME)
        }
    }

    /// Describes a quantity, a metric or a ratio, stored in `unit`, which is absent for a dimensionless one.
    pub(crate) fn decimal_schema(unit: Option<&str>) -> RefOr<Schema> {
        let description = match unit {
            None => "An exact decimal number, without unit.".to_owned(),
            Some(unit) => format!("An exact decimal number, in {unit}."),
        };

        ObjectBuilder::new()
            .schema_type(Type::String)
            .format(Some(SchemaFormat::Custom("decimal".to_owned())))
            .description(Some(description))
            .examples(["0.5"])
            .into()
    }
}

#[cfg(test)]
mod tests {
    use rust_decimal::dec;

    use crate::{
        Decimal, Energy, EnergyUnit, Fraction, FractionUnit, InexactError, Length, LengthUnit, Metric, ParseError,
        Period, PeriodUnit, PowerUnit, PriceUnit, Time, TimeUnit, Unit,
    };

    /// Checks that `text` reads as a metric of `U` that displays as `text`.
    fn assert_round_trip<U: Unit>(text: &str) {
        assert_eq!(text.parse::<Metric<U>>().unwrap().to_string(), text);
    }

    #[test]
    fn metrics_convert_exactly_and_compare_across_units() {
        let energy = Energy::from_kilowatt_hours(dec!(1.5));

        assert_eq!(energy.canonicalize().unwrap().value(), dec!(1500));
        assert_eq!(energy.canonicalize().unwrap().unit(), EnergyUnit::WattHour);
        assert_eq!(
            Energy::new(250).convert_to(EnergyUnit::KilowattHour).unwrap().value(),
            dec!(0.25)
        );
        assert_eq!(energy, Energy::from_watt_hours(1500));
        assert!(Energy::from_watt_hours(1001) > Energy::from_kilowatt_hours(1));
        assert_eq!(
            Period::from_years(1).convert_to(PeriodUnit::Month).unwrap().value(),
            dec!(12)
        );
    }

    #[test]
    fn metrics_reject_a_conversion_a_decimal_cannot_hold_exactly() {
        let precise = dec!(7.0000000000000000000000000001);

        assert_eq!(Period::from_years(precise).canonicalize(), Err(InexactError));
        assert_eq!(
            Period::from_months(precise).convert_to(PeriodUnit::Year),
            Err(InexactError)
        );
        assert_eq!(Period::from_months(1).convert_to(PeriodUnit::Year), Err(InexactError));
        assert_eq!(
            Energy::new(Decimal::MAX)
                .convert_to(EnergyUnit::KilowattHour)
                .unwrap()
                .value(),
            Decimal::MAX / dec!(1000)
        );
        assert_ne!(Period::from_years(precise), Period::from_months(84));
        assert!(Period::from_years(precise) > Period::from_months(84));
    }

    #[test]
    fn metrics_read_a_number_followed_by_a_unit_and_display_as_they_were_read() {
        assert_eq!("5 s".parse::<Time>().unwrap(), Time::from_seconds(5));
        assert_eq!(" 1.5h ".parse::<Time>().unwrap(), Time::new(5400));
        assert_eq!("1.5 kWh".parse::<Energy>().unwrap(), Energy::new(1500));
        assert_eq!("0.2 mm".parse::<Length>().unwrap(), Length::new(200));
        assert_eq!("1 yr".parse::<Period>().unwrap(), Period::from_months(12));
        assert_eq!("0.35".parse::<Fraction>().unwrap(), Fraction::new(dec!(0.35)));

        assert_round_trip::<TimeUnit>("2.5 h");
        assert_round_trip::<TimeUnit>("5 s");
        assert_round_trip::<EnergyUnit>("1.50 kWh");
        assert_round_trip::<PowerUnit>("110 W");
        assert_round_trip::<LengthUnit>("400 µm");
        assert_round_trip::<PriceUnit>("-12.40 €");
        assert_round_trip::<PeriodUnit>("3 mo");
        assert_round_trip::<FractionUnit>("0.35");
    }

    #[test]
    fn metrics_reject_a_text_without_a_number_or_one_of_their_units() {
        assert_eq!("s".parse::<Time>(), Err(ParseError::MissingNumber("s".to_owned())));
        assert_eq!(
            "1.2.3 s".parse::<Time>(),
            Err(ParseError::InvalidNumber("1.2.3 s".to_owned()))
        );
        assert_eq!(
            "1.00000000000000000000000000001 s".parse::<Time>(),
            Err(ParseError::InvalidNumber(
                "1.00000000000000000000000000001 s".to_owned()
            ))
        );
        assert_eq!(
            "1.0000000000000000000000000001 h".parse::<Time>(),
            Err(ParseError::Inexact("1.0000000000000000000000000001 h".to_owned()))
        );
        assert_eq!(
            "5".parse::<Time>(),
            Err(ParseError::MissingUnit {
                text: "5".to_owned(),
                dimension: "Time"
            })
        );
        assert_eq!(
            "5 min".parse::<Time>().unwrap_err().to_string(),
            "`min` is not a unit of Time in `5 min`: expected one of s, h"
        );
        assert_eq!(
            "35 %".parse::<Fraction>().unwrap_err().to_string(),
            "`%` is not a unit of Fraction in `35 %`: expected no unit"
        );
    }

    #[test]
    fn metric_arithmetic_keeps_quantities_exact() {
        let energy = Energy::from_kilowatt_hours(1)
            .checked_add(Energy::from_watt_hours(dec!(0.1)))
            .unwrap();

        assert_eq!(energy, Energy::new(dec!(1000.1)));
        assert_eq!(
            energy.checked_sub(Energy::new(dec!(0.1))).unwrap(),
            Energy::from_kilowatt_hours(1)
        );
        assert_eq!(
            Energy::from_kilowatt_hours(2).checked_mul(dec!(1.5)).unwrap(),
            Energy::from_kilowatt_hours(3)
        );
        assert_eq!(
            Energy::from_kilowatt_hours(3).checked_div(dec!(2)).unwrap(),
            Energy::new(1500)
        );
    }

    #[test]
    fn metric_arithmetic_rejects_a_result_a_decimal_cannot_hold_exactly() {
        assert_eq!(Energy::new(Decimal::MAX).checked_add(Energy::new(1)), Err(InexactError));
        assert_eq!(
            Energy::new(dec!(0.0000000000001)).checked_mul(dec!(0.0000000000000001)),
            Err(InexactError)
        );
        assert_eq!(Energy::new(1).checked_div(dec!(3)), Err(InexactError));
        assert_eq!(Energy::new(1).checked_div(Decimal::ZERO), Err(InexactError));
    }

    #[cfg(feature = "serde")]
    #[test]
    fn metrics_serialize_as_exact_decimal_strings_in_their_storage_units() {
        assert_eq!(
            serde_json::to_string(&Energy::from_kilowatt_hours(2)).unwrap(),
            r#""2000""#
        );
        assert_eq!(
            serde_json::to_string(&crate::Fraction::new(dec!(0.35))).unwrap(),
            r#""0.35""#
        );
    }
}
