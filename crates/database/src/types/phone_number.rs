use derive_more::Display;
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use sqlx::{Database, Decode, Encode, Type, encode::IsNull, error::BoxDynError};
use thiserror::Error;

use crate::TryFromSql;

/// Why text is not a phone number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("the phone number is invalid")]
pub struct PhoneNumberError;

/// A phone number in its international E.164 form, such as `+33297000000`: a `+`, then 7 to 15 digits starting with
/// the country code, a French number having 9 digits after `+33`.
///
/// Building or deserializing one reads it as people write it: spaces, dots, dashes, slashes and grouping
/// parentheses are ignored, an optional French trunk prefix `(0)` is ignored only after `+33` or `0033`, `00`
/// stands for `+`, and a number without a country prefix, such as `02 97 00 00 00`, is French. One read from the
/// database must already be in E.164 form.
#[derive(Debug, Display, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(try_from = "String"))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct PhoneNumber(String);

impl PhoneNumber {
    /// The country code of numbers written without one.
    const FRANCE: &str = "33";

    /// Reads `text` as written by people, French without a country prefix.
    pub fn new(text: &str) -> Result<Self, PhoneNumberError> {
        let without_separators: String = text
            .chars()
            .filter(|character| !character.is_whitespace() && !matches!(character, '.' | '-' | '/'))
            .collect();

        let without_optional_trunk = if without_separators.contains("(0)") {
            let Some(national) = without_separators
                .strip_prefix("+33(0)")
                .or_else(|| without_separators.strip_prefix("0033(0)"))
            else {
                return Err(PhoneNumberError);
            };

            if national.contains("(0)") {
                return Err(PhoneNumberError);
            }

            format!("+{}{national}", Self::FRANCE)
        } else {
            without_separators
        };

        let digits: String = without_optional_trunk
            .chars()
            .filter(|character| !matches!(character, '(' | ')'))
            .collect();

        let international = match (
            digits.strip_prefix('+').or_else(|| digits.strip_prefix("00")),
            digits.strip_prefix('0'),
        ) {
            (Some(international), _) => format!("+{international}"),
            (None, Some(national)) => format!("+{}{national}", Self::FRANCE),
            (None, None) => return Err(PhoneNumberError),
        };

        Self::try_from_sql(international)
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFromSql for PhoneNumber {
    type Sql = String;
    type Error = PhoneNumberError;

    fn try_from_sql(text: String) -> Result<Self, PhoneNumberError> {
        let Some(digits) = text.strip_prefix('+') else {
            return Err(PhoneNumberError);
        };

        let is_e164 = (7..=15).contains(&digits.len())
            && digits.bytes().all(|byte| byte.is_ascii_digit())
            && !digits.starts_with('0');

        let is_valid_if_french = digits
            .strip_prefix(Self::FRANCE)
            .is_none_or(|national| national.len() == 9 && !national.starts_with('0'));

        if !is_e164 || !is_valid_if_french {
            return Err(PhoneNumberError);
        }

        Ok(Self(text))
    }
}

impl TryFrom<String> for PhoneNumber {
    type Error = PhoneNumberError;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        Self::new(&text)
    }
}

impl<DB: Database> Type<DB> for PhoneNumber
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

impl<'q, DB: Database> Encode<'q, DB> for PhoneNumber
where
    String: Encode<'q, DB>,
{
    fn encode_by_ref(&self, buffer: &mut DB::ArgumentBuffer) -> Result<IsNull, BoxDynError> {
        self.0.encode_by_ref(buffer)
    }
}

impl<'r, DB: Database> Decode<'r, DB> for PhoneNumber
where
    String: Decode<'r, DB>,
{
    fn decode(value: DB::ValueRef<'r>) -> Result<Self, BoxDynError> {
        PhoneNumber::try_from_sql(String::decode(value)?).map_err(Into::into)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phone_numbers_are_read_as_written_and_french_without_a_country_prefix() {
        for (written, international) in [
            ("02 97 00 00 00", "+33297000000"),
            ("02.97.00.00.00", "+33297000000"),
            ("06-12-34-56-78", "+33612345678"),
            ("+33 2 97 00 00 00", "+33297000000"),
            ("+33 (0)2 97 00 00 00", "+33297000000"),
            ("0033 2 97 00 00 00", "+33297000000"),
            ("0033 (0)2 97 00 00 00", "+33297000000"),
            ("+44 20 7946 0000", "+442079460000"),
            ("+1 (212) 555-0100", "+12125550100"),
        ] {
            assert_eq!(PhoneNumber::new(written).unwrap().as_str(), international, "{written}");
        }
    }

    #[test]
    fn phone_numbers_need_a_plausible_length_and_only_digits() {
        for invalid in [
            "",
            "297000000",
            "02 97 00 00",
            "02 97 00 00 00 0",
            "+33 02 97 00 00 00",
            "+0 297 000 000",
            "+44 20",
            "+44 2079 4600 0000 00",
            "02 97 00 00 0A",
            "+33 297 000 00 ext. 1",
            "+39 (0)6 1234 5678",
            "+33 2 (0)97 00 00 00",
        ] {
            assert_eq!(PhoneNumber::new(invalid), Err(PhoneNumberError), "{invalid}");
        }
    }

    #[test]
    fn stored_phone_numbers_are_read_only_in_e164_form() {
        assert_eq!(
            PhoneNumber::try_from_sql("+33297000000".to_owned()).unwrap().as_str(),
            "+33297000000"
        );

        for written in ["0297000000", "+33 2 97 00 00 00"] {
            assert_eq!(
                PhoneNumber::try_from_sql(written.to_owned()),
                Err(PhoneNumberError),
                "{written}"
            );
        }
    }
}
