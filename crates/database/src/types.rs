use std::fmt;

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Why a value was rejected.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum ValueError {
    #[error("the text is blank")]
    Blank,
    #[error("the text contains a NUL character")]
    Nul,
    #[error("the value is out of its range")]
    OutOfRange,
}

/// Text with at least one non-whitespace character and no NUL character, such as a name. Building or deserializing
/// one trims its surrounding whitespace; one read from the database keeps the stored text exactly.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(try_from = "String"))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct NonBlank(String);

impl NonBlank {
    /// Validates `text` once its surrounding whitespace is dropped.
    pub fn new(text: &str) -> Result<Self, ValueError> {
        let text = text.trim();

        if text.is_empty() {
            return Err(ValueError::Blank);
        }

        if text.contains('\0') {
            return Err(ValueError::Nul);
        }

        Ok(Self(text.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    fn from_stored(text: String) -> Result<Self, ValueError> {
        if text.is_empty() {
            return Err(ValueError::Blank);
        }

        if text.contains('\0') {
            return Err(ValueError::Nul);
        }

        Ok(Self(text))
    }
}

impl TryFrom<String> for NonBlank {
    type Error = ValueError;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        Self::new(&text)
    }
}

impl fmt::Display for NonBlank {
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

mod sqlx_impl {
    use sqlx::{Database, Decode, Encode, Type, encode::IsNull, error::BoxDynError};

    use super::NonBlank;

    impl<DB: Database> Type<DB> for NonBlank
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

    impl<'q, DB: Database> Encode<'q, DB> for NonBlank
    where
        String: Encode<'q, DB>,
    {
        fn encode_by_ref(&self, buffer: &mut DB::ArgumentBuffer) -> Result<IsNull, BoxDynError> {
            self.0.encode_by_ref(buffer)
        }
    }

    impl<'r, DB: Database> Decode<'r, DB> for NonBlank
    where
        String: Decode<'r, DB>,
    {
        fn decode(value: DB::ValueRef<'r>) -> Result<Self, BoxDynError> {
            NonBlank::from_stored(String::decode(value)?).map_err(Into::into)
        }
    }
}

/// A quantity that is at least zero, such as a price.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, sqlx::Type)]
#[sqlx(transparent, no_pg_array)]
#[cfg_attr(feature = "serde", derive(Serialize), serde(transparent))]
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
    fn non_blank_text_is_trimmed_and_neither_blank_nor_holding_nul() {
        assert_eq!(NonBlank::new("  Local Lorient ").unwrap().as_str(), "Local Lorient");
        assert_eq!(NonBlank::new(" \t "), Err(ValueError::Blank));
        assert_eq!(NonBlank::new("Local\0Lorient"), Err(ValueError::Nul));
    }

    #[test]
    fn stored_non_blank_text_is_kept_exactly() {
        for text in [" Local", "Local ", "\u{00a0}Local"] {
            assert_eq!(NonBlank::from_stored(text.to_owned()).unwrap().as_str(), text);
        }

        assert_eq!(NonBlank::from_stored(String::new()), Err(ValueError::Blank));
        assert_eq!(NonBlank::from_stored("Local\0Lorient".to_owned()), Err(ValueError::Nul));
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
