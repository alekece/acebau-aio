use derive_more::Display;
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use sqlx::{Database, Decode, Encode, Type, encode::IsNull, error::BoxDynError};
use thiserror::Error;

use crate::types::TryFromSql;

/// Why text is not non-blank.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum NonBlankError {
    #[error("the text is blank")]
    Blank,
    /// A character text may not hold, such as NUL.
    #[error("the text contains the character {0:?}")]
    InvalidCharacter(char),
}

/// Text with at least one non-whitespace character and no NUL character, such as a name. Building or deserializing
/// one trims its surrounding whitespace; one read from the database keeps the stored text exactly.
#[derive(Debug, Display, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(try_from = "String"))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct NonBlank(String);

impl NonBlank {
    /// Validates `text` once its surrounding whitespace is dropped.
    pub fn new(text: &str) -> Result<Self, NonBlankError> {
        let text = text.trim();

        if text.is_empty() {
            return Err(NonBlankError::Blank);
        }

        if let Some(character) = text.chars().find(|&character| character == '\0') {
            return Err(NonBlankError::InvalidCharacter(character));
        }

        Ok(Self(text.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFromSql for NonBlank {
    type Sql = String;
    type Error = NonBlankError;

    fn try_from_sql(text: String) -> Result<Self, NonBlankError> {
        if text.trim().is_empty() {
            return Err(NonBlankError::Blank);
        }

        if let Some(character) = text.chars().find(|&character| character == '\0') {
            return Err(NonBlankError::InvalidCharacter(character));
        }

        Ok(Self(text))
    }
}

impl TryFrom<String> for NonBlank {
    type Error = NonBlankError;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        Self::new(&text)
    }
}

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
        NonBlank::try_from_sql(String::decode(value)?).map_err(Into::into)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn non_blank_text_is_trimmed_and_neither_blank_nor_holding_nul() {
        assert_eq!(NonBlank::new("  Local Lorient ").unwrap().as_str(), "Local Lorient");
        assert_eq!(NonBlank::new(" \t "), Err(NonBlankError::Blank));
        assert_eq!(
            NonBlank::new("Local\0Lorient"),
            Err(NonBlankError::InvalidCharacter('\0'))
        );
    }

    #[test]
    fn stored_non_blank_text_is_kept_exactly() {
        for text in [" Local", "Local ", "\u{00a0}Local"] {
            assert_eq!(NonBlank::try_from_sql(text.to_owned()).unwrap().as_str(), text);
        }

        assert_eq!(NonBlank::try_from_sql(String::new()), Err(NonBlankError::Blank));
        assert_eq!(
            NonBlank::try_from_sql("\u{00a0} \t".to_owned()),
            Err(NonBlankError::Blank)
        );
        assert_eq!(
            NonBlank::try_from_sql("Local\0Lorient".to_owned()),
            Err(NonBlankError::InvalidCharacter('\0'))
        );
    }
}
