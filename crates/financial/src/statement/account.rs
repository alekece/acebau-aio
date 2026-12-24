use std::borrow::Cow;

use derive_more::Display;
use iban::{Iban as AccountNumber, IbanLike};
use thiserror::Error;

/// An account identifier outside its electronic format.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum AccountError {
    #[error("expected an IBAN in electronic format with a valid checksum")]
    InvalidIban,
    #[error("expected a currency code of three uppercase letters")]
    InvalidCurrency,
}

/// A bank account number in electronic format, without spaces.
#[derive(Debug, Display, Clone, Copy, PartialEq, Eq, Hash)]
#[display("{}", self.as_str())]
#[cfg_attr(feature = "serde", derive(serde::Deserialize), serde(try_from = "String"))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema), schema(value_type = String))]
pub struct Iban(AccountNumber);

impl Iban {
    pub fn as_str(&self) -> &str {
        self.0.electronic_str()
    }
}

impl TryFrom<String> for Iban {
    type Error = AccountError;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        let iban = Self(text.parse().map_err(|_| AccountError::InvalidIban)?);

        if iban.as_str() != text {
            return Err(AccountError::InvalidIban);
        }

        Ok(iban)
    }
}

#[cfg(feature = "serde")]
impl serde::Serialize for Iban {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

/// A three-letter currency code in uppercase ASCII.
#[derive(Debug, Display, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(try_from = "String")
)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema), schema(value_type = String))]
pub struct CurrencyCode(Cow<'static, str>);

impl CurrencyCode {
    pub const EUR: Self = Self(Cow::Borrowed("EUR"));

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for CurrencyCode {
    type Error = AccountError;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        if text.len() != 3 || !text.bytes().all(|byte| byte.is_ascii_uppercase()) {
            return Err(AccountError::InvalidCurrency);
        }

        Ok(Self(Cow::Owned(text)))
    }
}
