use derive_more::Display;
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use sqlx::{Database, Decode, Encode, Type, encode::IsNull, error::BoxDynError};
use thiserror::Error;
use url::Url;

use crate::TryFromSql;

/// Why text is not a web address.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("the web address is not an absolute http or https URL")]
pub struct WebAddressError;

/// The address of a web page, such as `https://example.com/item`: an absolute URL whose scheme is `http` or `https`,
/// with a host. Building or deserializing one trims its surrounding whitespace; one read from the database keeps the
/// stored text exactly.
#[derive(Debug, Display, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(try_from = "String"))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema), schema(format = "uri"))]
pub struct WebAddress(String);

impl WebAddress {
    /// Validates `text` once its surrounding whitespace is dropped.
    pub fn new(text: &str) -> Result<Self, WebAddressError> {
        Self::try_from_sql(text.trim().to_owned())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFromSql for WebAddress {
    type Sql = String;
    type Error = WebAddressError;

    fn try_from_sql(text: String) -> Result<Self, WebAddressError> {
        let url = Url::parse(&text).map_err(|_| WebAddressError)?;

        if !matches!(url.scheme(), "http" | "https") {
            return Err(WebAddressError);
        }

        Ok(Self(text))
    }
}

impl TryFrom<String> for WebAddress {
    type Error = WebAddressError;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        Self::new(&text)
    }
}

impl<DB: Database> Type<DB> for WebAddress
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

impl<'q, DB: Database> Encode<'q, DB> for WebAddress
where
    String: Encode<'q, DB>,
{
    fn encode_by_ref(&self, buffer: &mut DB::ArgumentBuffer) -> Result<IsNull, BoxDynError> {
        self.0.encode_by_ref(buffer)
    }
}

impl<'r, DB: Database> Decode<'r, DB> for WebAddress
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
    fn web_addresses_are_trimmed_and_need_an_http_or_https_scheme_and_a_host() {
        for (address, expected) in [
            (" https://example.com/item ", "https://example.com/item"),
            ("http://example.com", "http://example.com"),
            ("HTTPS://example.com", "HTTPS://example.com"),
        ] {
            assert_eq!(WebAddress::new(address).unwrap().as_str(), expected);
        }

        for invalid in [
            "javascript:alert(1)",
            "java\tscript:alert(1)",
            "data:text/html,<script>alert(1)</script>",
            "ftp://example.com",
            "mailto:contact@example.com",
            "example.com",
            "//example.com",
            "/item",
            "http://",
            "",
        ] {
            assert_eq!(WebAddress::new(invalid), Err(WebAddressError), "{invalid}");
        }
    }

    #[test]
    fn stored_web_addresses_are_kept_exactly() {
        assert_eq!(
            WebAddress::try_from_sql("https://example.com/Item".to_owned())
                .unwrap()
                .as_str(),
            "https://example.com/Item"
        );
        assert_eq!(
            WebAddress::try_from_sql("javascript:alert(1)".to_owned()),
            Err(WebAddressError)
        );
    }
}
