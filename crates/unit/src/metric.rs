use std::{
    cmp::Ordering,
    ops::{Add, Div, Mul, Sub},
};

use crate::{Decimal, Unit};

/// An exact quantity of a dimension, such as 450 € or 2 kWh, in one of its units.
///
/// Two metrics compare by the quantity they hold, whatever their units: 1 kWh equals 1000 Wh. A metric is stored,
/// serialized and described in its dimension's smallest unit.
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

    /// The same quantity in `unit`. Exact unless `unit` is larger and the value does not divide exactly.
    #[must_use]
    pub fn convert_to(self, unit: U) -> Self {
        if unit == self.unit {
            return self;
        }

        Self::with_unit(self.value * self.unit.factor() / unit.factor(), unit)
    }

    /// The same quantity in the dimension's smallest unit, which only multiplies and is always exact.
    #[must_use]
    pub fn canonicalize(self) -> Self {
        self.convert_to(U::default())
    }
}

impl<U: Unit> PartialEq for Metric<U> {
    fn eq(&self, other: &Self) -> bool {
        self.canonicalize().value == other.canonicalize().value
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
        self.canonicalize().value.cmp(&other.canonicalize().value)
    }
}

/// The sum, in the dimension's smallest unit.
impl<U: Unit> Add for Metric<U> {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        Self::new(self.canonicalize().value + other.canonicalize().value)
    }
}

/// The difference, in the dimension's smallest unit.
impl<U: Unit> Sub for Metric<U> {
    type Output = Self;

    fn sub(self, other: Self) -> Self {
        Self::new(self.canonicalize().value - other.canonicalize().value)
    }
}

impl<U: Unit> Mul<Decimal> for Metric<U> {
    type Output = Self;

    fn mul(self, factor: Decimal) -> Self {
        Self::with_unit(self.value * factor, self.unit)
    }
}

impl<U: Unit> Div<Decimal> for Metric<U> {
    type Output = Self;

    fn div(self, divisor: Decimal) -> Self {
        Self::with_unit(self.value / divisor, self.unit)
    }
}

#[cfg(feature = "serde")]
mod serde {
    use ::serde::{Deserialize, Deserializer, Serialize, Serializer};

    use super::*;
    use crate::storage;

    impl<U: Unit> Serialize for Metric<U> {
        fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
            storage::serialize(self.canonicalize().value, serializer)
        }
    }

    impl<'de, U: Unit> Deserialize<'de> for Metric<U> {
        fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
            storage::deserialize(deserializer).map(Self::new)
        }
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
            <Decimal as Encode<'q, DB>>::encode_by_ref(&self.canonicalize().value, buffer)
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
mod utoipa {
    use std::borrow::Cow;

    use ::utoipa::{
        PartialSchema, ToSchema,
        openapi::{RefOr, schema::Schema},
    };

    use super::*;
    use crate::storage;

    impl<U: Unit> PartialSchema for Metric<U> {
        fn schema() -> RefOr<Schema> {
            storage::schema(&U::default().to_string())
        }
    }

    impl<U: Unit> ToSchema for Metric<U> {
        fn name() -> Cow<'static, str> {
            Cow::Borrowed(U::NAME)
        }
    }
}

#[cfg(test)]
mod tests {
    use rust_decimal::dec;

    use crate::{Energy, EnergyUnit, Period, PeriodUnit};

    #[test]
    fn metrics_convert_exactly_and_compare_across_units() {
        let energy = Energy::from_kilowatt_hours(dec!(1.5));

        assert_eq!(energy.canonicalize().value(), dec!(1500));
        assert_eq!(energy.canonicalize().unit(), EnergyUnit::WattHour);
        assert_eq!(
            Energy::new(250).convert_to(EnergyUnit::KilowattHour).value(),
            dec!(0.25)
        );
        assert_eq!(energy, Energy::from_watt_hours(1500));
        assert!(Energy::from_watt_hours(1001) > Energy::from_kilowatt_hours(1));
        assert_eq!(Period::from_years(1).convert_to(PeriodUnit::Month).value(), dec!(12));
    }

    #[test]
    fn metric_arithmetic_keeps_quantities_exact() {
        let energy = Energy::from_kilowatt_hours(1) + Energy::from_watt_hours(dec!(0.1));

        assert_eq!(energy, Energy::new(dec!(1000.1)));
        assert_eq!(energy - Energy::new(dec!(0.1)), Energy::from_kilowatt_hours(1));
        assert_eq!(
            Energy::from_kilowatt_hours(2) * dec!(1.5),
            Energy::from_kilowatt_hours(3)
        );
        assert_eq!(Energy::from_kilowatt_hours(3) / dec!(2), Energy::new(1500));
    }
}
