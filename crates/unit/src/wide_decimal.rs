use std::{
    fmt,
    marker::PhantomData,
    ops::{Add, Mul, Sub},
    str::FromStr,
};

use bigdecimal::BigDecimal;
use num_rational::BigRational;
use num_traits::Zero;

use crate::{Decimal, ParseError, Price, Scalar};

/// A finite decimal in the storage unit of `Q` that can exceed the range or precision of [`crate::Decimal`].
/// Parsing and displaying a value preserves all decimal places, including trailing zeros.
#[derive(Debug, Clone, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct WideDecimal<Q> {
    value: BigDecimal,
    quantity: PhantomData<Q>,
}

impl<Q> WideDecimal<Q> {
    fn new(value: BigDecimal) -> Self {
        Self {
            value,
            quantity: PhantomData,
        }
    }

    fn from_decimal(value: Decimal) -> Self {
        Self::new(BigDecimal::new(value.mantissa().into(), value.scale().into()))
    }
}

impl From<Price> for WideDecimal<Price> {
    fn from(price: Price) -> Self {
        Self::from_decimal(price.value())
    }
}

impl From<Scalar> for WideDecimal<Scalar> {
    fn from(quantity: Scalar) -> Self {
        Self::from_decimal(quantity.value())
    }
}

impl WideDecimal<Scalar> {
    fn rational(&self) -> BigRational {
        let scale = self.value.fractional_digit_count().max(0);
        let numerator = self.value.with_scale(scale).into_bigint_and_scale().0;
        let denominator = BigDecimal::from(1).with_scale(scale).into_bigint_and_scale().0;

        BigRational::new(numerator, denominator)
    }

    /// The smallest positive whole number that makes the product an integer.
    pub fn integer_multiplier(&self) -> Self {
        Self::new(BigDecimal::from(self.rational().denom().clone()))
    }

    /// The quotient rounded up to a whole number, or none for a zero divisor.
    pub fn checked_div_ceil(&self, divisor: &Self) -> Option<Self> {
        if divisor.value.is_zero() {
            return None;
        }

        let quotient = (self.rational() / divisor.rational()).ceil().to_integer();

        Some(Self::new(BigDecimal::from(quotient)))
    }
}

impl Mul for &WideDecimal<Scalar> {
    type Output = WideDecimal<Scalar>;

    fn mul(self, other: Self) -> Self::Output {
        WideDecimal::new(&self.value * &other.value)
    }
}

impl<Q> Add for &WideDecimal<Q> {
    type Output = WideDecimal<Q>;

    fn add(self, other: Self) -> Self::Output {
        WideDecimal::new(&self.value + &other.value)
    }
}

impl<Q> Sub for &WideDecimal<Q> {
    type Output = WideDecimal<Q>;

    fn sub(self, other: Self) -> Self::Output {
        WideDecimal::new(&self.value - &other.value)
    }
}

impl<Q> fmt::Display for WideDecimal<Q> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.value.write_plain_string(formatter)
    }
}

impl<Q> FromStr for WideDecimal<Q> {
    type Err = ParseError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let unsigned = text.strip_prefix('-').unwrap_or(text);
        let digits = |part: &str| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit());

        let valid = match unsigned.split_once('.') {
            Some((whole, fraction)) => digits(whole) && digits(fraction),
            None => digits(unsigned),
        };

        if !valid {
            return Err(ParseError::InvalidNumber);
        }

        text.parse().map(Self::new).map_err(|_| ParseError::InvalidNumber)
    }
}

#[cfg(feature = "serde")]
mod serde {
    use serde::{Deserialize, Deserializer, Serialize, Serializer, de};

    use super::WideDecimal;

    impl<Q> Serialize for WideDecimal<Q> {
        fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
            serializer.collect_str(self)
        }
    }

    impl<'de, Q> Deserialize<'de> for WideDecimal<Q> {
        fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
            String::deserialize(deserializer)?.parse().map_err(de::Error::custom)
        }
    }
}

#[cfg(feature = "sqlx")]
mod sqlx {
    use sqlx::{Database, Decode, Encode, Type, encode::IsNull, error::BoxDynError};

    use super::WideDecimal;

    impl<Q, DB: Database> Type<DB> for WideDecimal<Q>
    where
        String: Type<DB>,
    {
        fn type_info() -> DB::TypeInfo {
            String::type_info()
        }
    }

    impl<'q, Q, DB: Database> Encode<'q, DB> for WideDecimal<Q>
    where
        String: Encode<'q, DB>,
    {
        fn encode_by_ref(&self, buffer: &mut DB::ArgumentBuffer) -> Result<IsNull, BoxDynError> {
            self.to_string().encode(buffer)
        }
    }

    impl<'r, Q, DB: Database> Decode<'r, DB> for WideDecimal<Q>
    where
        &'r str: Decode<'r, DB>,
    {
        fn decode(value: DB::ValueRef<'r>) -> Result<Self, BoxDynError> {
            Ok(<&str>::decode(value)?.parse()?)
        }
    }
}

#[cfg(feature = "utoipa")]
mod utoipa {
    use std::borrow::Cow;

    use utoipa::{
        PartialSchema, ToSchema,
        openapi::{RefOr, schema::Schema},
    };

    use super::WideDecimal;

    impl<Q: ToSchema> PartialSchema for WideDecimal<Q> {
        fn schema() -> RefOr<Schema> {
            Q::schema()
        }
    }

    impl<Q: ToSchema> ToSchema for WideDecimal<Q> {
        fn name() -> Cow<'static, str> {
            format!("Wide{}", Q::name()).into()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn division_rounds_up_only_after_comparing_every_decimal_place() {
        let amount = "1000000000000000000000000000000.0001"
            .parse::<WideDecimal<Scalar>>()
            .unwrap();
        let size = "2.5".parse::<WideDecimal<Scalar>>().unwrap();
        let count = amount.checked_div_ceil(&size).unwrap();

        assert_eq!(count.to_string(), "400000000000000000000000000001");
        assert_eq!((&count * &size).to_string(), "1000000000000000000000000000002.5");
        assert_eq!(size.integer_multiplier().to_string(), "2");
        assert_eq!(count.integer_multiplier().to_string(), "1");
        assert_eq!(size.checked_div_ceil(&size).unwrap().to_string(), "1");
        assert_eq!(size.checked_div_ceil(&WideDecimal::default()), None);
    }

    #[test]
    fn sums_keep_small_fractions_beside_large_quantities() {
        let whole = WideDecimal::from(Scalar::from_number(Decimal::MAX));
        let fraction = WideDecimal::from("0.001".parse::<Scalar>().unwrap());

        assert_eq!((&whole + &fraction).to_string(), "79228162514264337593543950335.001");
    }

    #[test]
    fn amounts_keep_all_places_when_subtracted() {
        let due = "80000000000000000000000000000.00"
            .parse::<WideDecimal<Price>>()
            .unwrap();
        let credit = WideDecimal::from(Price::from_euros(1));

        assert_eq!((&credit - &due).to_string(), "-79999999999999999999999999999.00");
        assert_eq!((&due - &due).to_string(), "0.00");
    }

    #[test]
    fn only_plain_decimal_numbers_are_accepted() {
        for input in ["", " ", "NaN", "1_000", "1e100000000", "--1", "1.", "1.2.3"] {
            assert!(input.parse::<WideDecimal<Price>>().is_err());
        }
    }

    #[cfg(feature = "serde")]
    #[test]
    fn small_ratios_keep_their_scale_without_exponents() {
        let json = r#""0.000000000000000000000000000010""#;
        let ratio: WideDecimal<Scalar> = serde_json::from_str(json).unwrap();

        assert_eq!(serde_json::to_string(&ratio).unwrap(), json);
    }
}
