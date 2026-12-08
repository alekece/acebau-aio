use std::{
    cmp::Ordering,
    ops::{Add, Div, Mul, Sub},
};

use crate::{Decimal, Metric, Unit};

/// An exact rate of one dimension per another, such as 0.18 €/kWh or 450 €/month, in one unit of each.
///
/// Two ratios compare by the rate they hold, whatever their units: 450 €/month equals 5400 €/year. A ratio is
/// stored, serialized and described in its numerator's smallest unit per its denominator's largest unit.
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

    /// The same rate in `numerator` per `denominator`. Exact unless the value does not divide exactly.
    #[must_use]
    pub fn convert_to(self, numerator: N, denominator: D) -> Self {
        if (numerator, denominator) == (self.numerator, self.denominator) {
            return self;
        }

        let value = self.value * self.numerator.factor() * denominator.factor()
            / (numerator.factor() * self.denominator.factor());

        Self::with_units(value, numerator, denominator)
    }

    /// The same rate in the units it is stored in, which only multiplies and is always exact.
    #[must_use]
    pub fn canonicalize(self) -> Self {
        self.convert_to(N::default(), D::largest())
    }
}

/// A rate of zero.
impl<N: Unit, D: Unit> Default for Ratio<N, D> {
    fn default() -> Self {
        Self::new(Decimal::ZERO)
    }
}

impl<N: Unit, D: Unit> PartialEq for Ratio<N, D> {
    fn eq(&self, other: &Self) -> bool {
        self.canonicalize().value == other.canonicalize().value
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
        self.canonicalize().value.cmp(&other.canonicalize().value)
    }
}

/// The sum, in the units ratios are stored in.
impl<N: Unit, D: Unit> Add for Ratio<N, D> {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        Self::new(self.canonicalize().value + other.canonicalize().value)
    }
}

/// The difference, in the units ratios are stored in.
impl<N: Unit, D: Unit> Sub for Ratio<N, D> {
    type Output = Self;

    fn sub(self, other: Self) -> Self {
        Self::new(self.canonicalize().value - other.canonicalize().value)
    }
}

impl<N: Unit, D: Unit> Mul<Decimal> for Ratio<N, D> {
    type Output = Self;

    fn mul(self, factor: Decimal) -> Self {
        Self::with_units(self.value * factor, self.numerator, self.denominator)
    }
}

impl<N: Unit, D: Unit> Div<Decimal> for Ratio<N, D> {
    type Output = Self;

    fn div(self, divisor: Decimal) -> Self {
        Self::with_units(self.value / divisor, self.numerator, self.denominator)
    }
}

/// The quantity of the numerator's dimension over `metric`, such as the price of some energy, in the numerator's
/// smallest unit.
impl<N: Unit, D: Unit> Mul<Metric<D>> for Ratio<N, D> {
    type Output = Metric<N>;

    fn mul(self, metric: Metric<D>) -> Metric<N> {
        let metric = metric.canonicalize();

        Metric::new(self.value * self.numerator.factor() * metric.value() / self.denominator.factor())
    }
}

#[cfg(feature = "serde")]
mod serde {
    use ::serde::{Deserialize, Deserializer, Serialize, Serializer};

    use super::*;
    use crate::storage;

    impl<N: Unit, D: Unit> Serialize for Ratio<N, D> {
        fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
            storage::serialize(self.canonicalize().value, serializer)
        }
    }

    impl<'de, N: Unit, D: Unit> Deserialize<'de> for Ratio<N, D> {
        fn deserialize<De: Deserializer<'de>>(deserializer: De) -> Result<Self, De::Error> {
            storage::deserialize(deserializer).map(Self::new)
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
            <Decimal as Encode<'q, DB>>::encode_by_ref(&self.canonicalize().value, buffer)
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
    use crate::storage;

    impl<N: Unit, D: Unit> PartialSchema for Ratio<N, D> {
        fn schema() -> RefOr<Schema> {
            storage::schema(&format!("{}/{}", N::default(), D::largest()))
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

    use crate::{Energy, EnergyUnit, PeriodUnit, Price, PricePerEnergy, PricePerPeriod, PriceUnit};

    #[test]
    fn ratios_convert_exactly_to_their_storage_units() {
        let monthly = PricePerPeriod::with_units(450, PriceUnit::Euro, PeriodUnit::Month);
        let per_watt_hour = PricePerEnergy::with_units(dec!(0.0002), PriceUnit::Euro, EnergyUnit::WattHour);

        assert_eq!(monthly.canonicalize().value(), dec!(5400));
        assert_eq!(monthly.canonicalize().denominator(), PeriodUnit::Year);
        assert_eq!(monthly, PricePerPeriod::new(5400));
        assert_eq!(per_watt_hour.canonicalize().value(), dec!(0.2));
        assert!(PricePerPeriod::new(5401) > monthly);
    }

    #[test]
    fn ratio_arithmetic_keeps_quantities_exact() {
        let price = PricePerEnergy::new(dec!(0.2016));

        assert_eq!(price * Energy::from_watt_hours(500), Price::new(dec!(0.1008)));
        assert_eq!(price * Energy::from_kilowatt_hours(2), Price::new(dec!(0.4032)));
        assert_eq!(
            price + PricePerEnergy::new(dec!(0.0984)),
            PricePerEnergy::new(dec!(0.3))
        );
        assert_eq!(price - price, PricePerEnergy::default());
        assert_eq!(price * dec!(2) / dec!(4), PricePerEnergy::new(dec!(0.1008)));
    }
}
