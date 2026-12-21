use derive_more::Display;
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use sqlx::{Database, Decode, Encode, Type, encode::IsNull, error::BoxDynError};
use thiserror::Error;

use crate::TryFromSql;

/// Why text is not a shade.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("the shade is not a hexadecimal colour or a supported gradient")]
pub struct ShadeError;

/// A solid colour written `#rrggbb`, or a gradient written `linear-gradient(to right, #rrggbb, #rrggbb)`.
/// A gradient has two to four colours and runs `to right` or `to bottom right`. Input is trimmed and hexadecimal
/// digits are lowercased before storage.
#[derive(Debug, Display, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(try_from = "String"))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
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
        let solid = |colour: &str| {
            colour.strip_prefix('#').is_some_and(|digits| {
                digits.len() == 6
                    && digits
                        .bytes()
                        .all(|digit| digit.is_ascii_digit() || (b'a'..=b'f').contains(&digit))
            })
        };

        let is_gradient = text
            .strip_prefix("linear-gradient(")
            .and_then(|gradient| gradient.strip_suffix(')'))
            .and_then(|gradient| gradient.split_once(", "))
            .is_some_and(|(direction, colours)| {
                let colours = colours.split(", ");
                matches!(direction, "to right" | "to bottom right")
                    && (2..=4).contains(&colours.clone().count())
                    && colours.into_iter().all(solid)
            });

        if !solid(&text) && !is_gradient {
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
    fn gradients_keep_two_to_four_colours_with_a_supported_direction() {
        for valid in [
            "linear-gradient(to right, #112233, #445566)",
            "linear-gradient(to bottom right, #112233, #445566, #778899, #aabbcc)",
        ] {
            assert_eq!(Shade::new(&valid.to_ascii_uppercase()).unwrap().as_str(), valid);
        }

        for invalid in [
            "linear-gradient(to right, #112233)",
            "linear-gradient(to right, #112233, #445566, #778899, #aabbcc, #000000)",
            "linear-gradient(to left, #112233, #445566)",
            "linear-gradient(to right, #112233, red)",
            "linear-gradient(to right, #112233 20%, #445566)",
        ] {
            assert_eq!(Shade::new(invalid), Err(ShadeError), "{invalid}");
        }
    }

    #[test]
    fn stored_shades_must_be_in_lowercase() {
        assert_eq!(Shade::try_from_sql("#6f4e37".to_owned()).unwrap().as_str(), "#6f4e37");
        assert_eq!(Shade::try_from_sql("#6F4E37".to_owned()), Err(ShadeError));
    }
}
