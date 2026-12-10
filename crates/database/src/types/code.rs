use std::collections::HashSet;

use derive_more::Display;
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::types::NonBlank;

/// Why text is not a code.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum CodeError {
    #[error("the code is empty")]
    Empty,
    #[error("the code contains whitespace or a NUL character")]
    Separator,
    /// A name with no letter or digit cannot be abbreviated.
    #[error("the name has no letter or digit to make a code from")]
    Unabbreviable,
}

/// A short code that stands for a value in SKUs, such as `LUM`: text without whitespace or NUL character. Building
/// or deserializing one trims its surrounding whitespace.
#[derive(Debug, Display, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, sqlx::Type)]
#[sqlx(transparent)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(try_from = "String"))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct Code(String);

impl Code {
    /// The number of letters or digits of a name a code keeps.
    const ABBREVIATION_LENGTH: usize = 3;

    /// Validates `text` once its surrounding whitespace is dropped.
    pub fn new(text: &str) -> Result<Self, CodeError> {
        let text = text.trim();

        if text.is_empty() {
            return Err(CodeError::Empty);
        }

        if text
            .chars()
            .any(|character| character.is_whitespace() || character == '\0')
        {
            return Err(CodeError::Separator);
        }

        Ok(Self(text.to_owned()))
    }

    /// The code of a new value named `name` among values coded `taken`: the first three letters or digits of `name`
    /// in capitals, followed by the smallest number from 2 that makes it absent from `taken` when they already are.
    /// Fails with [`CodeError::Unabbreviable`] when `name` has no letter or digit.
    pub fn abbreviate(name: &NonBlank, taken: &HashSet<Code>) -> Result<Self, CodeError> {
        let abbreviation: String = name
            .as_str()
            .chars()
            .filter(|character| character.is_alphanumeric())
            .take(Self::ABBREVIATION_LENGTH)
            .flat_map(char::to_uppercase)
            .collect();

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

    fn abbreviate(name: &str, taken: &[&str]) -> Result<Code, CodeError> {
        let taken = taken.iter().map(|text| code(text)).collect();

        Code::abbreviate(&NonBlank::new(name).unwrap(), &taken)
    }

    #[test]
    fn codes_are_trimmed_and_hold_no_whitespace_or_nul() {
        assert_eq!(code(" LUM ").to_string(), "LUM");
        assert_eq!(Code::new(" "), Err(CodeError::Empty));
        assert_eq!(Code::new("LU M"), Err(CodeError::Separator));
        assert_eq!(Code::new("LU\0M"), Err(CodeError::Separator));
    }

    #[test]
    fn names_are_abbreviated_to_their_first_three_letters_in_capitals_numbered_when_taken() {
        assert_eq!(abbreviate("Lumen", &[]), Ok(code("LUM")));
        assert_eq!(abbreviate("Lumière", &["LUM"]), Ok(code("LUM2")));
        assert_eq!(abbreviate("Lumineux", &["LUM", "LUM2", "LUM4"]), Ok(code("LUM3")));
        assert_eq!(abbreviate("l'été", &[]), Ok(code("LÉT")));
        assert_eq!(abbreviate("O 2", &[]), Ok(code("O2")));
        assert_eq!(abbreviate("—", &[]), Err(CodeError::Unabbreviable));
    }
}
