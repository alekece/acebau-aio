use std::collections::HashSet;

use derive_more::Display;
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use sqlx::{
    Database, Decode, Encode, Type,
    encode::IsNull,
    error::BoxDynError,
    postgres::{PgHasArrayType, PgTypeInfo},
};
use thiserror::Error;

use crate::{TryFromSql, types::NonBlank};

/// Why text is not a code.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum CodeError {
    #[error("the code is empty")]
    Empty,
    /// A character a code may not hold: whitespace or NUL.
    #[error("the code contains the character {0:?}")]
    InvalidCharacter(char),
    /// A name with no letter cannot be abbreviated.
    #[error("the name has no letter to make a code from")]
    Unabbreviable,
}

/// How a name is shortened into a code.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Abbreviation {
    /// Its first three letters, Lumen making `LUM`.
    Letters,
    /// The first two letters of each of its words, Bleu ciel making `BLCI`.
    Words,
}

impl Abbreviation {
    /// The number of letters of a name [`Abbreviation::Letters`] keeps.
    const LETTERS_LEN: usize = 3;
    /// The number of letters of each word of a name [`Abbreviation::Words`] keeps.
    const WORD_LEN: usize = 2;

    /// The letters of `name` this abbreviation keeps, in capitals.
    fn apply(self, name: &str) -> String {
        match self {
            Self::Letters => Self::capitals(name, Self::LETTERS_LEN),
            Self::Words => name
                .split_whitespace()
                .map(|word| Self::capitals(word, Self::WORD_LEN))
                .collect(),
        }
    }

    /// The first `count` letters of `text` in capitals.
    fn capitals(text: &str, count: usize) -> String {
        text.chars()
            .filter(|character| character.is_alphabetic())
            .take(count)
            .flat_map(char::to_uppercase)
            .collect()
    }
}

/// A short code that stands for a value in SKUs, such as `LUM`: text without whitespace or NUL character. Building
/// or deserializing one trims its surrounding whitespace; one read from the database keeps the stored text exactly.
#[derive(Debug, Display, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(try_from = "String"))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct Code(String);

impl Code {
    /// Validates `text` once its surrounding whitespace is dropped.
    pub fn new(text: &str) -> Result<Self, CodeError> {
        Self::try_from_sql(text.trim().to_owned())
    }

    /// The code of a new value named `name` among values coded `taken`: the letters of `name` `abbreviation` keeps,
    /// in capitals, followed by the smallest number from 2 that makes it absent from `taken` when they already are.
    /// Fails with [`CodeError::Unabbreviable`] when `name` has no letter.
    pub fn abbreviate(name: &NonBlank, taken: &HashSet<Code>, abbreviation: Abbreviation) -> Result<Self, CodeError> {
        Self::numbered(abbreviation.apply(name.as_str()), taken)
    }

    /// `abbreviation` as a code, followed by the smallest number from 2 that makes it absent from `taken` when it
    /// already is. Fails with [`CodeError::Unabbreviable`] when it is empty.
    fn numbered(abbreviation: String, taken: &HashSet<Code>) -> Result<Self, CodeError> {
        if abbreviation.is_empty() {
            return Err(CodeError::Unabbreviable);
        }

        let code = Self(abbreviation);

        if !taken.contains(&code) {
            return Ok(code);
        }

        let numbered = (2u64..)
            .map(|number| Self(format!("{code}{number}")))
            .find(|numbered| !taken.contains(numbered))
            .unwrap_or(code);

        Ok(numbered)
    }
}

impl<DB: Database> Type<DB> for Code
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

impl PgHasArrayType for Code {
    fn array_type_info() -> PgTypeInfo {
        String::array_type_info()
    }

    fn array_compatible(type_info: &PgTypeInfo) -> bool {
        String::array_compatible(type_info)
    }
}

impl<'q, DB: Database> Encode<'q, DB> for Code
where
    String: Encode<'q, DB>,
{
    fn encode_by_ref(&self, buffer: &mut DB::ArgumentBuffer) -> Result<IsNull, BoxDynError> {
        self.0.encode_by_ref(buffer)
    }
}

impl<'r, DB: Database> Decode<'r, DB> for Code
where
    String: Decode<'r, DB>,
{
    fn decode(value: DB::ValueRef<'r>) -> Result<Self, BoxDynError> {
        Self::try_from_sql(String::decode(value)?).map_err(Into::into)
    }
}

impl TryFromSql for Code {
    type Sql = String;
    type Error = CodeError;

    fn try_from_sql(text: String) -> Result<Self, CodeError> {
        if text.is_empty() {
            return Err(CodeError::Empty);
        }

        if let Some(character) = text
            .chars()
            .find(|&character| character.is_whitespace() || character == '\0')
        {
            return Err(CodeError::InvalidCharacter(character));
        }

        Ok(Self(text))
    }
}

impl TryFrom<String> for Code {
    type Error = CodeError;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        Self::new(&text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn code(text: &str) -> Code {
        Code::new(text).unwrap()
    }

    fn abbreviate(name: &str, taken: &[&str], abbreviation: Abbreviation) -> Result<Code, CodeError> {
        let taken = taken.iter().map(|text| code(text)).collect();

        Code::abbreviate(&NonBlank::new(name).unwrap(), &taken, abbreviation)
    }

    #[test]
    fn codes_are_trimmed_and_hold_no_whitespace_or_nul() {
        assert_eq!(code(" LUM ").to_string(), "LUM");
        assert_eq!(Code::new(" "), Err(CodeError::Empty));
        assert_eq!(Code::new("LU M"), Err(CodeError::InvalidCharacter(' ')));
        assert_eq!(Code::new("LU\u{00a0}M"), Err(CodeError::InvalidCharacter('\u{00a0}')));
        assert_eq!(Code::new("LU\0M"), Err(CodeError::InvalidCharacter('\0')));
    }

    #[sqlx::test]
    async fn stored_codes_are_read_exactly_and_only_when_valid(pool: sqlx::PgPool) {
        let read = |text: &'static str| {
            sqlx::query_scalar::<_, Code>("SELECT $1::text")
                .bind(text)
                .fetch_one(&pool)
        };

        assert_eq!(read("LUM").await.unwrap(), code("LUM"));

        for text in ["", " LUM", "LUM ", "LU\u{00a0}M"] {
            assert!(read(text).await.is_err(), "{text:?}");
        }
    }

    #[test]
    fn names_are_abbreviated_to_their_first_three_letters_in_capitals_numbered_when_taken() {
        assert_eq!(abbreviate("Lumen", &[], Abbreviation::Letters), Ok(code("LUM")));
        assert_eq!(abbreviate("Lumière", &["LUM"], Abbreviation::Letters), Ok(code("LUM2")));
        assert_eq!(
            abbreviate("Lumineux", &["LUM", "LUM2", "LUM4"], Abbreviation::Letters),
            Ok(code("LUM3"))
        );
        assert_eq!(abbreviate("l'été", &[], Abbreviation::Letters), Ok(code("LÉT")));
        assert_eq!(abbreviate("A2ble", &[], Abbreviation::Letters), Ok(code("ABL")));
        assert_eq!(abbreviate("O 2", &[], Abbreviation::Letters), Ok(code("O")));
        assert_eq!(
            abbreviate("123", &[], Abbreviation::Letters),
            Err(CodeError::Unabbreviable)
        );
        assert_eq!(
            abbreviate("—", &[], Abbreviation::Letters),
            Err(CodeError::Unabbreviable)
        );
    }

    #[test]
    fn names_are_abbreviated_to_two_capital_letters_of_each_word_numbered_when_taken() {
        assert_eq!(abbreviate("Café", &[], Abbreviation::Words), Ok(code("CA")));
        assert_eq!(abbreviate("Blé", &[], Abbreviation::Words), Ok(code("BL")));
        assert_eq!(abbreviate("Bleu ciel", &[], Abbreviation::Words), Ok(code("BLCI")));
        assert_eq!(abbreviate("Cachou", &["CA"], Abbreviation::Words), Ok(code("CA2")));
        assert_eq!(abbreviate("Vert d'eau", &[], Abbreviation::Words), Ok(code("VEDE")));
        assert_eq!(abbreviate("M 2", &[], Abbreviation::Words), Ok(code("M")));
        assert_eq!(
            abbreviate("12 — 3", &[], Abbreviation::Words),
            Err(CodeError::Unabbreviable)
        );
    }
}
