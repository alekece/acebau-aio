use std::{
    cmp::Ordering,
    fmt,
    hash::{Hash, Hasher},
    str::FromStr,
};

use num_rational::BigRational;

use crate::{
    Decimal, EnergyUnit, MassUnit, Metric, ParseError, PeriodUnit, PricePerEnergy, PricePerMass, PricePerPeriod,
    PricePerTime, PriceUnit, TimePerPeriod, TimeUnit, Unit,
    rational::{InexactError, ToDecimal, ToRational},
};

/// An exact rate of one dimension per another, such as 0.18 €/kWh or 450 €/month, in one unit of each.
///
/// Two ratios compare by the rate they hold, whatever their units: 450 €/month equals 5400 €/year. A ratio is
/// stored, serialized and described in its numerator's smallest unit per its denominator's largest unit.
/// Converting gives the exact result or fails with an [`InexactError`], never rounding; a calculation runs on
/// [`Exact`](crate::Exact) values.
#[derive(Debug, Clone, Copy)]
pub struct Ratio<N: Unit, D: Unit> {
    value: Decimal,
    numerator: N,
    denominator: D,
}

impl<N: Unit, D: Unit> Ratio<N, D> {
    /// A rate of `value` `numerator` per `denominator`.
    pub fn with_units(value: impl Into<Decimal>, numerator: N, denominator: D) -> Self {
        Self {
            value: value.into(),
            numerator,
            denominator,
        }
    }

    /// The value in the ratio's own units.
    pub fn value(self) -> Decimal {
        self.value
    }

    pub fn numerator(self) -> N {
        self.numerator
    }

    pub fn denominator(self) -> D {
        self.denominator
    }

    /// The same rate in `numerator` per `denominator`, unless a decimal cannot hold it exactly.
    pub fn convert_to(self, numerator: N, denominator: D) -> Result<Self, InexactError> {
        if (numerator, denominator) == (self.numerator, self.denominator) {
            return Ok(self);
        }

        let value =
            (self.exact() * denominator.factor().to_rational() / numerator.factor().to_rational()).to_decimal()?;

        Ok(Self::with_units(value, numerator, denominator))
    }

    /// The same rate in the units it is stored in, unless it is too large for a decimal.
    pub fn canonicalize(self) -> Result<Self, InexactError> {
        self.convert_to(N::default(), D::largest())
    }

    /// The symbol of `numerator` per `denominator`, such as `€/kWh`, where `1` stands for a numerator without
    /// symbol; absent when neither has one.
    fn symbol(numerator: N, denominator: D) -> Option<String> {
        match (numerator.symbol(), denominator.symbol()) {
            (Some(numerator), Some(denominator)) => Some(format!("{numerator}/{denominator}")),
            (Some(numerator), None) => Some(numerator.to_owned()),
            (None, Some(denominator)) => Some(format!("1/{denominator}")),
            (None, None) => None,
        }
    }

    /// A rate of `value` in its default units: the numerator's smallest per the denominator's largest.
    pub(crate) fn with_default_units(value: Decimal) -> Self {
        Self::with_units(value, N::default(), D::largest())
    }

    /// The exact rate in the numerator's smallest unit per the denominator's smallest unit.
    pub(crate) fn exact(self) -> BigRational {
        self.value.to_rational() * self.numerator.factor().to_rational() / self.denominator.factor().to_rational()
    }
}

impl PricePerEnergy {
    pub fn from_euros_per_kilowatt_hour(value: impl Into<Decimal>) -> Self {
        Self::with_units(value, PriceUnit::Euro, EnergyUnit::KilowattHour)
    }
}

impl PricePerTime {
    pub fn from_euros_per_hour(value: impl Into<Decimal>) -> Self {
        Self::with_units(value, PriceUnit::Euro, TimeUnit::Hour)
    }
}

impl PricePerPeriod {
    pub fn from_euros_per_year(value: impl Into<Decimal>) -> Self {
        Self::with_units(value, PriceUnit::Euro, PeriodUnit::Year)
    }
}

impl PricePerMass {
    pub fn from_euros_per_kilogram(value: impl Into<Decimal>) -> Self {
        Self::with_units(value, PriceUnit::Euro, MassUnit::Kilogram)
    }
}

impl TimePerPeriod {
    pub fn from_hours_per_year(value: impl Into<Decimal>) -> Self {
        Self::with_units(value, TimeUnit::Hour, PeriodUnit::Year)
    }
}

/// A rate of zero.
impl<N: Unit, D: Unit> Default for Ratio<N, D> {
    fn default() -> Self {
        Self::with_default_units(Decimal::ZERO)
    }
}

/// The value followed by the units' symbols, such as `450 €/mo`.
impl<N: Unit, D: Unit> fmt::Display for Ratio<N, D> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match Self::symbol(self.numerator, self.denominator) {
            Some(symbol) => write!(formatter, "{} {symbol}", self.value),
            None => write!(formatter, "{}", self.value),
        }
    }
}

/// A number followed by the symbols of a numerator unit and a denominator unit, such as `450 €/mo` or `0.25€/kWh`, in
/// those units; a `1` before the `/` stands for a numerator without symbol, as in `0.5 1/h`.
impl<N: Unit, D: Unit> FromStr for Ratio<N, D> {
    type Err = ParseError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let (numerator, denominator) = text.split_once('/').unwrap_or((text, ""));
        let numerator = numerator.trim();

        let numerator = match numerator.rsplit_once(char::is_whitespace) {
            Some((number, "1")) if N::parse("").is_ok() => number,
            _ => numerator,
        };

        let metric: Metric<N> = numerator.parse()?;
        let denominator = D::parse(denominator)?;
        let ratio = Self::with_units(metric.value(), metric.unit(), denominator);

        ratio.canonicalize().map_err(|_| ParseError::Inexact)?;

        Ok(ratio)
    }
}

impl<N: Unit, D: Unit> PartialEq for Ratio<N, D> {
    fn eq(&self, other: &Self) -> bool {
        self.exact() == other.exact()
    }
}

impl<N: Unit, D: Unit> Eq for Ratio<N, D> {}

/// Consistent with equality: 450 €/month hashes as 5400 €/year.
impl<N: Unit, D: Unit> Hash for Ratio<N, D> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.exact().hash(state);
    }
}

impl<N: Unit, D: Unit> PartialOrd for Ratio<N, D> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl<N: Unit, D: Unit> Ord for Ratio<N, D> {
    fn cmp(&self, other: &Self) -> Ordering {
        self.exact().cmp(&other.exact())
    }
}

#[cfg(feature = "serde")]
mod serde {
    use ::serde::{Deserialize, Deserializer, Serialize, Serializer, ser::Error};

    use super::*;
    use crate::metric::serde::deserialize_decimal;

    impl<N: Unit, D: Unit> Serialize for Ratio<N, D> {
        fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
            let ratio = self.canonicalize().map_err(S::Error::custom)?;

            serializer.collect_str(&ratio.value)
        }
    }

    impl<'de, N: Unit, D: Unit> Deserialize<'de> for Ratio<N, D> {
        fn deserialize<De: Deserializer<'de>>(deserializer: De) -> Result<Self, De::Error> {
            deserialize_decimal(deserializer).map(Self::with_default_units)
        }
    }
}

#[cfg(feature = "sqlx")]
mod sqlx {
    use ::sqlx::{Database, Decode, Encode, Type, encode::IsNull, error::BoxDynError};

    use super::*;

    impl<N: Unit, D: Unit, DB: Database> Type<DB> for Ratio<N, D>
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

    impl<'q, N: Unit, D: Unit, DB: Database> Encode<'q, DB> for Ratio<N, D>
    where
        Decimal: Encode<'q, DB>,
    {
        fn encode_by_ref(&self, buffer: &mut DB::ArgumentBuffer) -> Result<IsNull, BoxDynError> {
            <Decimal as Encode<'q, DB>>::encode_by_ref(&self.canonicalize()?.value, buffer)
        }
    }

    impl<'r, N: Unit, D: Unit, DB: Database> Decode<'r, DB> for Ratio<N, D>
    where
        Decimal: Decode<'r, DB>,
    {
        fn decode(value: DB::ValueRef<'r>) -> Result<Self, BoxDynError> {
            <Decimal as Decode<'r, DB>>::decode(value).map(Self::with_default_units)
        }
    }
}

#[cfg(feature = "utoipa")]
mod utoipa {
    use std::borrow::Cow;

    use ::utoipa::{
        PartialSchema, ToSchema,
        openapi::{RefOr, schema::Schema},
    };

    use super::*;
    use crate::metric::utoipa::decimal_schema;

    impl<N: Unit, D: Unit> PartialSchema for Ratio<N, D> {
        fn schema() -> RefOr<Schema> {
            decimal_schema(Self::symbol(N::default(), D::largest()).as_deref())
        }
    }

    impl<N: Unit, D: Unit> ToSchema for Ratio<N, D> {
        fn name() -> Cow<'static, str> {
            Cow::Owned(format!("{}Per{}", N::NAME, D::NAME))
        }
    }
}

#[cfg(test)]
mod tests {
    use std::hash::{BuildHasher, RandomState};

    use rust_decimal::dec;

    use crate::{
        EnergyUnit, InexactError, ParseError, PeriodUnit, PricePerEnergy, PricePerPeriod, PricePerTime, PriceUnit,
        Ratio, ScalarUnit, TimePerPeriod, TimeUnit,
    };

    #[test]
    fn ratios_convert_exactly_to_their_storage_units() {
        let monthly = PricePerPeriod::with_units(450, PriceUnit::Euro, PeriodUnit::Month);
        let per_watt_hour = PricePerEnergy::with_units(dec!(0.0002), PriceUnit::Euro, EnergyUnit::WattHour);

        assert_eq!(monthly.canonicalize().unwrap().value(), dec!(5400));
        assert_eq!(monthly.canonicalize().unwrap().denominator(), PeriodUnit::Year);
        assert_eq!(monthly, PricePerPeriod::from_euros_per_year(5400));
        assert_eq!(per_watt_hour.canonicalize().unwrap().value(), dec!(0.2));
        assert!(PricePerPeriod::from_euros_per_year(5401) > monthly);
        assert_eq!(
            PricePerPeriod::from_euros_per_year(5400)
                .convert_to(PriceUnit::Euro, PeriodUnit::Month)
                .unwrap()
                .value(),
            dec!(450)
        );
    }

    #[test]
    fn equal_ratios_hash_alike_whatever_their_units() {
        let hasher = RandomState::new();
        let monthly = PricePerPeriod::with_units(450, PriceUnit::Euro, PeriodUnit::Month);

        assert_eq!(
            hasher.hash_one(monthly),
            hasher.hash_one(PricePerPeriod::from_euros_per_year(dec!(5400.0)))
        );
    }

    #[test]
    fn ratios_reject_a_conversion_a_decimal_cannot_hold_exactly() {
        let monthly =
            PricePerPeriod::with_units(dec!(7.0000000000000000000000000001), PriceUnit::Euro, PeriodUnit::Month);

        assert_eq!(monthly.canonicalize(), Err(InexactError));
        assert_ne!(monthly, PricePerPeriod::from_euros_per_year(84));
        assert!(monthly > PricePerPeriod::from_euros_per_year(84));
        assert_eq!(
            PricePerPeriod::from_euros_per_year(1).convert_to(PriceUnit::Euro, PeriodUnit::Month),
            Err(InexactError)
        );
    }

    #[test]
    fn ratios_read_a_number_followed_by_their_units_and_display_as_they_were_read() {
        let monthly: PricePerPeriod = "450 €/mo".parse().unwrap();
        let yearly: PricePerPeriod = "5400 €/yr".parse().unwrap();

        assert_eq!(monthly, yearly);
        assert_eq!(monthly.to_string(), "450 €/mo");
        assert_eq!(yearly.to_string(), "5400 €/yr");
        assert_eq!(
            "0.25€/kWh".parse::<PricePerEnergy>().unwrap(),
            PricePerEnergy::from_euros_per_kilowatt_hour(dec!(0.25))
        );
        assert_eq!(
            "0.0002 €/Wh".parse::<PricePerEnergy>().unwrap().to_string(),
            "0.0002 €/Wh"
        );
        assert_eq!(
            "20 €/h".parse::<PricePerTime>().unwrap(),
            PricePerTime::from_euros_per_hour(20)
        );
        assert_eq!(
            "730 h/mo".parse::<TimePerPeriod>().unwrap(),
            TimePerPeriod::with_units(8760, TimeUnit::Hour, PeriodUnit::Year)
        );
        assert_eq!(
            "0.5 1/h".parse::<Ratio<ScalarUnit, TimeUnit>>().unwrap(),
            Ratio::with_units(dec!(0.5), ScalarUnit, TimeUnit::Hour)
        );
        assert_eq!(
            "0.5\t1/h".parse::<Ratio<ScalarUnit, TimeUnit>>().unwrap(),
            Ratio::with_units(dec!(0.5), ScalarUnit, TimeUnit::Hour)
        );
        assert_eq!(
            "\t1/h".parse::<Ratio<ScalarUnit, TimeUnit>>().unwrap(),
            Ratio::with_units(1, ScalarUnit, TimeUnit::Hour)
        );
    }

    #[test]
    fn ratios_reject_a_text_without_a_number_or_their_units() {
        assert_eq!("€/mo".parse::<PricePerPeriod>(), Err(ParseError::MissingNumber));
        assert_eq!(
            "450 €".parse::<PricePerPeriod>(),
            Err(ParseError::MissingUnit { dimension: "Period" })
        );
        assert_eq!(
            "450 $/mo".parse::<PricePerPeriod>().unwrap_err().to_string(),
            "`$` is not a unit of Price: expected one of €"
        );
        assert_eq!(
            "450 €/week".parse::<PricePerPeriod>().unwrap_err().to_string(),
            "`week` is not a unit of Period: expected one of mo, yr"
        );
        assert_eq!(
            "450 € 1/mo".parse::<PricePerPeriod>().unwrap_err().to_string(),
            "`€ 1` is not a unit of Price: expected one of €"
        );
    }

    #[test]
    fn ratios_read_only_rates_their_storage_units_hold_exactly() {
        let per_second: PricePerTime = "0.01 €/s".parse().unwrap();

        assert_eq!(per_second.canonicalize().unwrap().value(), dec!(36));
        assert_eq!(
            "7.0000000000000000000000000001 €/mo".parse::<PricePerPeriod>(),
            Err(ParseError::Inexact)
        );
    }

    #[cfg(feature = "serde")]
    #[test]
    fn ratios_serialize_as_exact_decimal_strings_in_their_storage_units() {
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
            serde_json::from_str::<PricePerEnergy>(r#""0.1""#).unwrap(),
            PricePerEnergy::from_euros_per_kilowatt_hour(dec!(0.1))
        );
    }

    #[cfg(feature = "serde")]
    #[test]
    fn ratios_only_deserialize_from_exact_decimal_strings() {
        for json in ["0.1", r#""cheap""#, r#""1.00000000000000000000000000001""#] {
            assert!(serde_json::from_str::<PricePerEnergy>(json).is_err(), "{json}");
        }
    }
}
