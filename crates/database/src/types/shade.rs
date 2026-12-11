use derive_more::Display;
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use sqlx::{Database, Decode, Encode, Type, encode::IsNull, error::BoxDynError};
use thiserror::Error;

use crate::TryFromSql;

/// Why text is not a shade.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("the shade is not a colour written #rrggbb")]
pub struct ShadeError;

/// The colour a colour name shows, written `#rrggbb` in lowercase hexadecimal, such as `#6f4e37`. Building or
/// deserializing one trims its surrounding whitespace and accepts uppercase digits, kept in lowercase; one read from
/// the database must already be in lowercase.
#[derive(Debug, Display, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(try_from = "String"))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema), schema(example = "#6f4e37"))]
pub struct Shade(String);

impl Shade {
    /// Validates `text` once its surrounding whitespace is dropped and its digits are in lowercase.
    pub fn new(text: &str) -> Result<Self, ShadeError> {
        Self::try_from_sql(text.trim().to_ascii_lowercase())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFromSql for Shade {
    type Sql = String;
    type Error = ShadeError;

    fn try_from_sql(text: String) -> Result<Self, ShadeError> {
        let is_shade = text.strip_prefix('#').is_some_and(|digits| {
            digits.len() == 6
                && digits
                    .bytes()
                    .all(|digit| digit.is_ascii_digit() || (b'a'..=b'f').contains(&digit))
        });

        if !is_shade {
            return Err(ShadeError);
        }

        Ok(Self(text))
    }
}

impl TryFrom<String> for Shade {
    type Error = ShadeError;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        Self::new(&text)
    }
}

impl<DB: Database> Type<DB> for Shade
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

impl<'q, DB: Database> Encode<'q, DB> for Shade
where
    String: Encode<'q, DB>,
{
    fn encode_by_ref(&self, buffer: &mut DB::ArgumentBuffer) -> Result<IsNull, BoxDynError> {
        self.0.encode_by_ref(buffer)
    }
}

impl<'r, DB: Database> Decode<'r, DB> for Shade
where
    String: Decode<'r, DB>,
{
    fn decode(value: DB::ValueRef<'r>) -> Result<Self, BoxDynError> {
        Self::try_from_sql(String::decode(value)?).map_err(Into::into)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shades_are_six_hexadecimal_digits_after_a_hash_kept_in_lowercase() {
        assert_eq!(Shade::new(" #6F4E37 ").unwrap().as_str(), "#6f4e37");
        assert_eq!(Shade::new("#000000").unwrap().as_str(), "#000000");

        for invalid in ["6f4e37", "#6f4e3", "#6f4e377", "#6f4e3g", "#fff", "# 6f4e37", ""] {
            assert_eq!(Shade::new(invalid), Err(ShadeError), "{invalid}");
        }
    }

    #[test]
    fn stored_shades_must_be_in_lowercase() {
        assert_eq!(Shade::try_from_sql("#6f4e37".to_owned()).unwrap().as_str(), "#6f4e37");
        assert_eq!(Shade::try_from_sql("#6F4E37".to_owned()), Err(ShadeError));
    }
}
