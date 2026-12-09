use std::fmt;

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Why a value was rejected.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum ValueError {
    #[error("the name is blank")]
    BlankName,
    #[error("the name contains a NUL character")]
    NulInName,
    #[error("the value is out of its range")]
    OutOfRange,
}

/// A record's name, never blank and without NUL characters. API input is trimmed when built; a stored name keeps
/// its original bytes.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(try_from = "String"))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct Name(String);

impl Name {
    /// Validates `name` once its surrounding whitespace is dropped.
    pub fn new(name: &str) -> Result<Self, ValueError> {
        let name = name.trim();

        if name.is_empty() {
            return Err(ValueError::BlankName);
        }

        if name.contains('\0') {
            return Err(ValueError::NulInName);
        }

        Ok(Self(name.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    #[cfg(feature = "sqlx")]
    fn from_stored(name: String) -> Result<Self, ValueError> {
        if name.is_empty() {
            return Err(ValueError::BlankName);
        }

        if name.contains('\0') {
            return Err(ValueError::NulInName);
        }

        Ok(Self(name))
    }
}

impl TryFrom<String> for Name {
    type Error = ValueError;

    fn try_from(name: String) -> Result<Self, Self::Error> {
        Self::new(&name)
    }
}

impl fmt::Display for Name {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

/// Deserializes a present field as its non-null value.
#[cfg(feature = "serde")]
pub fn deserialize_present<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    T::deserialize(deserializer).map(Some)
}

#[cfg(feature = "sqlx")]
mod sqlx_impl {
    use sqlx::{Database, Decode, Encode, Type, encode::IsNull, error::BoxDynError};

    use super::Name;

    impl<DB: Database> Type<DB> for Name
    where
        String: Type<DB>,
    {
        fn type_info() -> DB::TypeInfo {
            String::type_info()
        }

        fn compatible(type_info: &DB::TypeInfo) -> bool {
            String::compatible(type_info)
        }
    }

    impl<'q, DB: Database> Encode<'q, DB> for Name
    where
        String: Encode<'q, DB>,
    {
        fn encode_by_ref(&self, buffer: &mut DB::ArgumentBuffer) -> Result<IsNull, BoxDynError> {
            self.0.encode_by_ref(buffer)
        }
    }

    impl<'r, DB: Database> Decode<'r, DB> for Name
    where
        String: Decode<'r, DB>,
    {
        fn decode(value: DB::ValueRef<'r>) -> Result<Self, BoxDynError> {
            Name::from_stored(String::decode(value)?).map_err(Into::into)
        }
    }
}

/// A quantity that is at least zero, such as a price.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize), serde(transparent))]
#[cfg_attr(feature = "sqlx", derive(sqlx::Type), sqlx(transparent, no_pg_array))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct NonNegative<T>(T);

impl<T: PartialOrd + Default> NonNegative<T> {
    pub fn new(quantity: T) -> Result<Self, ValueError> {
        if quantity < T::default() {
            return Err(ValueError::OutOfRange);
        }

        Ok(Self(quantity))
    }
}

impl<T: Copy> NonNegative<T> {
    pub fn get(self) -> T {
        self.0
    }
}

// Not `#[serde(try_from = "T")]`: a generic `TryFrom<T> for NonNegative<T>` conflicts with the standard library's
// blanket implementation.
#[cfg(feature = "serde")]
impl<'de, T: Deserialize<'de> + PartialOrd + Default> Deserialize<'de> for NonNegative<T> {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Self::new(T::deserialize(deserializer)?).map_err(serde::de::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use acebau_unit::PricePerTime;
    use rust_decimal::dec;

    use super::*;

    #[test]
    fn names_are_trimmed_and_neither_blank_nor_holding_nul() {
        assert_eq!(Name::new("  Local Lorient ").unwrap().as_str(), "Local Lorient");
        assert_eq!(Name::new(" \t "), Err(ValueError::BlankName));
        assert_eq!(Name::new("Local\0Lorient"), Err(ValueError::NulInName));
    }

    #[cfg(feature = "sqlx")]
    #[test]
    fn stored_names_are_kept_exactly() {
        for name in [" Local", "Local ", "\u{00a0}Local"] {
            assert_eq!(Name::from_stored(name.to_owned()).unwrap().as_str(), name);
        }

        assert_eq!(Name::from_stored(String::new()), Err(ValueError::BlankName));
        assert_eq!(
            Name::from_stored("Local\0Lorient".to_owned()),
            Err(ValueError::NulInName)
        );
    }

    #[test]
    fn non_negative_quantities_reject_negative_ones() {
        assert_eq!(
            NonNegative::new(PricePerTime::default()).unwrap().get(),
            PricePerTime::default()
        );
        assert_eq!(
            NonNegative::new(PricePerTime::new(dec!(-0.01))),
            Err(ValueError::OutOfRange)
        );
    }
}
