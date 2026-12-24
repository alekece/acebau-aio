use std::{fmt, marker::PhantomData, ops::Sub, str::FromStr};

use bigdecimal::BigDecimal;

use crate::{ParseError, Price};

/// A finite decimal quantity in the storage unit of `Q`. It keeps all reported
/// decimal places, including trailing zeros, even beyond the range of one entry.
#[derive(Debug, Clone, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Reported<Q> {
    value: BigDecimal,
    quantity: PhantomData<Q>,
}

impl<Q> Reported<Q> {
    fn new(value: BigDecimal) -> Self {
        Self {
            value,
            quantity: PhantomData,
        }
    }
}

impl From<Price> for Reported<Price> {
    fn from(price: Price) -> Self {
        let euros = price.value();

        Self::new(BigDecimal::new(euros.mantissa().into(), euros.scale().into()))
    }
}

impl<Q> Sub for &Reported<Q> {
    type Output = Reported<Q>;

    fn sub(self, other: Self) -> Self::Output {
        Reported::new(&self.value - &other.value)
    }
}

impl<Q> fmt::Display for Reported<Q> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.value.write_plain_string(formatter)
    }
}

impl<Q> FromStr for Reported<Q> {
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

    use super::Reported;

    impl<Q> Serialize for Reported<Q> {
        fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
            serializer.collect_str(self)
        }
    }

    impl<'de, Q> Deserialize<'de> for Reported<Q> {
        fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
            String::deserialize(deserializer)?.parse().map_err(de::Error::custom)
        }
    }
}

#[cfg(feature = "sqlx")]
mod sqlx {
    use sqlx::{Database, Decode, Encode, Type, encode::IsNull, error::BoxDynError};

    use super::Reported;

    impl<Q, DB: Database> Type<DB> for Reported<Q>
    where
        String: Type<DB>,
    {
        fn type_info() -> DB::TypeInfo {
            String::type_info()
        }
    }

    impl<'q, Q, DB: Database> Encode<'q, DB> for Reported<Q>
    where
        String: Encode<'q, DB>,
    {
        fn encode_by_ref(&self, buffer: &mut DB::ArgumentBuffer) -> Result<IsNull, BoxDynError> {
            self.to_string().encode(buffer)
        }
    }

    impl<'r, Q, DB: Database> Decode<'r, DB> for Reported<Q>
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

    use super::Reported;

    impl<Q: ToSchema> PartialSchema for Reported<Q> {
        fn schema() -> RefOr<Schema> {
            Q::schema()
        }
    }

    impl<Q: ToSchema> ToSchema for Reported<Q> {
        fn name() -> Cow<'static, str> {
            format!("Reported{}", Q::name()).into()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(feature = "serde")]
    use crate::Scalar;

    #[test]
    fn amounts_keep_all_places_when_subtracted() {
        let due = "80000000000000000000000000000.00".parse::<Reported<Price>>().unwrap();
        let credit = Reported::from(Price::from_euros(1));

        assert_eq!((&credit - &due).to_string(), "-79999999999999999999999999999.00");
        assert_eq!((&due - &due).to_string(), "0.00");
    }

    #[test]
    fn only_plain_decimal_numbers_are_accepted() {
        for input in ["", " ", "NaN", "1_000", "1e100000000", "--1", "1.", "1.2.3"] {
            assert!(input.parse::<Reported<Price>>().is_err());
        }
    }

    #[cfg(feature = "serde")]
    #[test]
    fn small_ratios_keep_their_scale_without_exponents() {
        let json = r#""0.000000000000000000000000000010""#;
        let ratio: Reported<Scalar> = serde_json::from_str(json).unwrap();

        assert_eq!(serde_json::to_string(&ratio).unwrap(), json);
    }
}
