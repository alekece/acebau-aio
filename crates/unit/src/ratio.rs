use std::{cmp::Ordering, fmt, str::FromStr};

use num_rational::BigRational;

use crate::{
    Decimal, Metric, ParseError, Unit,
    rational::{InexactError, ToDecimal, ToRational},
};

/// An exact rate of one dimension per another, such as 0.18 €/kWh or 450 €/month, in one unit of each.
///
/// Two ratios compare by the rate they hold, whatever their units: 450 €/month equals 5400 €/year. A ratio is
/// stored, serialized and described in its numerator's smallest unit per its denominator's largest unit.
/// Converting and computing either give the exact result or fail with an [`InexactError`], never rounding.
#[derive(Debug, Clone, Copy)]
pub struct Ratio<N: Unit, D: Unit> {
    value: Decimal,
    numerator: N,
    denominator: D,
}

impl<N: Unit, D: Unit> Ratio<N, D> {
    /// A rate of `value` in the units it is stored in: the numerator's smallest per the denominator's largest.
    pub fn new(value: impl Into<Decimal>) -> Self {
        Self::with_units(value, N::default(), D::largest())
    }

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

    /// The sum, in the units ratios are stored in.
    pub fn checked_add(self, other: Self) -> Result<Self, InexactError> {
        Self::from_exact(self.exact() + other.exact())
    }

    /// The difference, in the units ratios are stored in.
    pub fn checked_sub(self, other: Self) -> Result<Self, InexactError> {
        Self::from_exact(self.exact() - other.exact())
    }

    /// The rate `factor` times, in the ratio's own units.
    pub fn checked_mul(self, factor: Decimal) -> Result<Self, InexactError> {
        let value = (self.value.to_rational() * factor.to_rational()).to_decimal()?;

        Ok(Self::with_units(value, self.numerator, self.denominator))
    }

    /// The rate divided by `divisor`, in the ratio's own units.
    pub fn checked_div(self, divisor: Decimal) -> Result<Self, InexactError> {
        if divisor.is_zero() {
            return Err(InexactError);
        }

        let value = (self.value.to_rational() / divisor.to_rational()).to_decimal()?;

        Ok(Self::with_units(value, self.numerator, self.denominator))
    }

    /// The quantity of the numerator's dimension over `metric`, such as the price of some energy, in the
    /// numerator's smallest unit.
    pub fn checked_mul_metric(self, metric: Metric<D>) -> Result<Metric<N>, InexactError> {
        (self.exact() * metric.exact()).to_decimal().map(Metric::new)
    }

    /// A rate in the units it is stored in from its exact value per the denominator's smallest unit.
    fn from_exact(exact: BigRational) -> Result<Self, InexactError> {
        (exact * D::largest().factor().to_rational())
            .to_decimal()
            .map(Self::new)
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

    /// The exact rate in the numerator's smallest unit per the denominator's smallest unit.
    pub(crate) fn exact(self) -> BigRational {
        self.value.to_rational() * self.numerator.factor().to_rational() / self.denominator.factor().to_rational()
    }
}

/// A rate of zero.
impl<N: Unit, D: Unit> Default for Ratio<N, D> {
    fn default() -> Self {
        Self::new(Decimal::ZERO)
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

        let metric: Metric<N> = numerator.parse().map_err(|error: ParseError| error.in_text(text))?;
        let denominator = D::parse(denominator).map_err(|error| error.in_text(text))?;
        let ratio = Self::with_units(metric.value(), metric.unit(), denominator);

        ratio
            .canonicalize()
            .map_err(|_| ParseError::Inexact(text.trim().to_owned()))?;

        Ok(ratio)
    }
}

impl<N: Unit, D: Unit> PartialEq for Ratio<N, D> {
    fn eq(&self, other: &Self) -> bool {
        self.exact() == other.exact()
    }
}

impl<N: Unit, D: Unit> Eq for Ratio<N, D> {}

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
            deserialize_decimal(deserializer).map(Self::new)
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
            <Decimal as Decode<'r, DB>>::decode(value).map(Self::new)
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
    use rust_decimal::dec;

    use crate::{
        Decimal, Energy, EnergyUnit, FractionUnit, InexactError, ParseError, PeriodUnit, Price, PricePerEnergy,
        PricePerPeriod, PricePerTime, PriceUnit, Ratio, TimePerPeriod, TimeUnit,
    };

    #[test]
    fn ratios_convert_exactly_to_their_storage_units() {
        let monthly = PricePerPeriod::with_units(450, PriceUnit::Euro, PeriodUnit::Month);
        let per_watt_hour = PricePerEnergy::with_units(dec!(0.0002), PriceUnit::Euro, EnergyUnit::WattHour);

        assert_eq!(monthly.canonicalize().unwrap().value(), dec!(5400));
        assert_eq!(monthly.canonicalize().unwrap().denominator(), PeriodUnit::Year);
        assert_eq!(monthly, PricePerPeriod::new(5400));
        assert_eq!(per_watt_hour.canonicalize().unwrap().value(), dec!(0.2));
        assert!(PricePerPeriod::new(5401) > monthly);
        assert_eq!(
            PricePerPeriod::new(5400)
                .convert_to(PriceUnit::Euro, PeriodUnit::Month)
                .unwrap()
                .value(),
            dec!(450)
        );
    }

    #[test]
    fn ratios_reject_a_conversion_a_decimal_cannot_hold_exactly() {
        let monthly =
            PricePerPeriod::with_units(dec!(7.0000000000000000000000000001), PriceUnit::Euro, PeriodUnit::Month);

        assert_eq!(monthly.canonicalize(), Err(InexactError));
        assert_ne!(monthly, PricePerPeriod::new(84));
        assert!(monthly > PricePerPeriod::new(84));
        assert_eq!(
            PricePerPeriod::new(1).convert_to(PriceUnit::Euro, PeriodUnit::Month),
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
            PricePerEnergy::new(dec!(0.25))
        );
        assert_eq!(
            "0.0002 €/Wh".parse::<PricePerEnergy>().unwrap().to_string(),
            "0.0002 €/Wh"
        );
        assert_eq!("20 €/h".parse::<PricePerTime>().unwrap(), PricePerTime::new(20));
        assert_eq!(
            "730 h/mo".parse::<TimePerPeriod>().unwrap(),
            TimePerPeriod::with_units(8760, TimeUnit::Hour, PeriodUnit::Year)
        );
        assert_eq!(
            "0.5 1/h".parse::<Ratio<FractionUnit, TimeUnit>>().unwrap(),
            Ratio::with_units(dec!(0.5), FractionUnit, TimeUnit::Hour)
        );
        assert_eq!(
            "0.5\t1/h".parse::<Ratio<FractionUnit, TimeUnit>>().unwrap(),
            Ratio::with_units(dec!(0.5), FractionUnit, TimeUnit::Hour)
        );
        assert_eq!(
            "\t1/h".parse::<Ratio<FractionUnit, TimeUnit>>().unwrap(),
            Ratio::with_units(1, FractionUnit, TimeUnit::Hour)
        );
    }

    #[test]
    fn ratios_reject_a_text_without_a_number_or_their_units() {
        assert_eq!(
            "€/mo".parse::<PricePerPeriod>(),
            Err(ParseError::MissingNumber("€/mo".to_owned()))
        );
        assert_eq!(
            "450 €".parse::<PricePerPeriod>(),
            Err(ParseError::MissingUnit {
                text: "450 €".to_owned(),
                dimension: "Period"
            })
        );
        assert_eq!(
            "450 $/mo".parse::<PricePerPeriod>().unwrap_err().to_string(),
            "`$` is not a unit of Price in `450 $/mo`: expected one of €"
        );
        assert_eq!(
            "450 €/week".parse::<PricePerPeriod>().unwrap_err().to_string(),
            "`week` is not a unit of Period in `450 €/week`: expected one of mo, yr"
        );
        assert_eq!(
            "450 € 1/mo".parse::<PricePerPeriod>().unwrap_err().to_string(),
            "`€ 1` is not a unit of Price in `450 € 1/mo`: expected one of €"
        );
    }

    #[test]
    fn ratios_read_only_rates_their_storage_units_hold_exactly() {
        let per_second: PricePerTime = "0.01 €/s".parse().unwrap();

        assert_eq!(per_second.canonicalize().unwrap().value(), dec!(36));
        assert_eq!(
            "7.0000000000000000000000000001 €/mo".parse::<PricePerPeriod>(),
            Err(ParseError::Inexact("7.0000000000000000000000000001 €/mo".to_owned()))
        );
    }

    #[test]
    fn ratio_arithmetic_keeps_quantities_exact() {
        let price = PricePerEnergy::new(dec!(0.2016));

        assert_eq!(
            price.checked_mul_metric(Energy::from_watt_hours(500)).unwrap(),
            Price::new(dec!(0.1008))
        );
        assert_eq!(
            price.checked_mul_metric(Energy::from_kilowatt_hours(2)).unwrap(),
            Price::new(dec!(0.4032))
        );
        assert_eq!(
            price.checked_add(PricePerEnergy::new(dec!(0.0984))).unwrap(),
            PricePerEnergy::new(dec!(0.3))
        );
        assert_eq!(price.checked_sub(price).unwrap(), PricePerEnergy::default());
        assert_eq!(
            price.checked_mul(dec!(2)).unwrap().checked_div(dec!(4)).unwrap(),
            PricePerEnergy::new(dec!(0.1008))
        );
    }

    #[test]
    fn ratio_arithmetic_gives_any_representable_result_and_rejects_the_others() {
        let price = PricePerEnergy::new(Decimal::MAX);

        assert_eq!(
            price.checked_mul_metric(Energy::from_kilowatt_hours(1)).unwrap(),
            Price::new(Decimal::MAX)
        );
        assert_eq!(
            price.checked_mul_metric(Energy::from_kilowatt_hours(2)),
            Err(InexactError)
        );
        assert_eq!(
            PricePerEnergy::new(dec!(0.0000000000001)).checked_mul_metric(Energy::new(dec!(0.0000000000000001))),
            Err(InexactError)
        );
        assert_eq!(price.checked_add(PricePerEnergy::new(1)), Err(InexactError));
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
            PricePerEnergy::new(dec!(0.1))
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
