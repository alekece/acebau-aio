use derive_more::Display;
use email_address::{EmailAddress, Options};
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use sqlx::{Database, Decode, Encode, Type, encode::IsNull, error::BoxDynError};
use thiserror::Error;
use url::Host;

use crate::TryFromSql;

/// Why text is not an email address.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("the email address is invalid")]
pub struct EmailError;

/// An email address, such as `contact@example.com`, without a display name, whose domain has a top-level domain and
/// is a valid hostname once converted to ASCII by IDNA, such as `café.fr`. Building or deserializing one trims its
/// surrounding whitespace; one read from the database keeps the stored text exactly.
#[derive(Debug, Display, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(try_from = "String"))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct Email(String);

impl Email {
    const OPTIONS: Options = Options {
        minimum_sub_domains: 2,
        allow_domain_literal: false,
        allow_display_text: false,
        allow_long_local_parts: false,
    };

    /// Validates `text` once its surrounding whitespace is dropped.
    pub fn new(text: &str) -> Result<Self, EmailError> {
        Self::try_from_sql(text.trim().to_owned())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFromSql for Email {
    type Sql = String;
    type Error = EmailError;

    fn try_from_sql(text: String) -> Result<Self, EmailError> {
        EmailAddress::parse_with_options(&text, Self::OPTIONS).map_err(|_| EmailError)?;

        let domain = text.rsplit_once('@').ok_or(EmailError)?.1;

        // URL parsing would decode a percent escape, which a mail domain cannot hold.
        if domain.contains('%') {
            return Err(EmailError);
        }

        let Ok(Host::Domain(ascii_domain)) = Host::parse(domain) else {
            return Err(EmailError);
        };

        let has_valid_domain = ascii_domain.split('.').all(|label| {
            !label.is_empty()
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
        });

        if !has_valid_domain {
            return Err(EmailError);
        }

        Ok(Self(text))
    }
}

impl TryFrom<String> for Email {
    type Error = EmailError;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        Self::new(&text)
    }
}

impl<DB: Database> Type<DB> for Email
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

impl<'q, DB: Database> Encode<'q, DB> for Email
where
    String: Encode<'q, DB>,
{
    fn encode_by_ref(&self, buffer: &mut DB::ArgumentBuffer) -> Result<IsNull, BoxDynError> {
        self.0.encode_by_ref(buffer)
    }
}

impl<'r, DB: Database> Decode<'r, DB> for Email
where
    String: Decode<'r, DB>,
{
    fn decode(value: DB::ValueRef<'r>) -> Result<Self, BoxDynError> {
        Email::try_from_sql(String::decode(value)?).map_err(Into::into)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn emails_are_trimmed_and_need_a_local_part_and_a_top_level_domain() {
        for (email, expected) in [
            (" leroy@leroymerlin.fr ", "leroy@leroymerlin.fr"),
            ("contact@café.fr", "contact@café.fr"),
            ("contact@q\u{301}atar.fr", "contact@q\u{301}atar.fr"),
        ] {
            assert_eq!(Email::new(email).unwrap().as_str(), expected);
        }

        for invalid in [
            "leroy@",
            "@leroymerlin.fr",
            "leroy",
            "leroy@leroymerlin",
            "leroy@[127.0.0.1]",
            "Leroy <leroy@leroymerlin.fr>",
            "leroy merlin@leroymerlin.fr",
            "leroy@leroy/merlin.fr",
            "leroy@-leroymerlin.fr",
            "leroy@leroymerlin-.fr",
            "contact@abc\u{5d0}.fr",
            "contact@ex%61mple.com",
            "",
        ] {
            assert_eq!(Email::new(invalid), Err(EmailError), "{invalid}");
        }
    }

    #[test]
    fn stored_emails_are_kept_exactly() {
        assert_eq!(
            Email::try_from_sql("Leroy@LeroyMerlin.fr".to_owned()).unwrap().as_str(),
            "Leroy@LeroyMerlin.fr"
        );
        assert_eq!(Email::try_from_sql(" leroy@leroymerlin.fr".to_owned()), Err(EmailError));
    }
}
