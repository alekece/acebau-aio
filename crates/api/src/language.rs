//! The language of labels in a response.

use acebau_unit::Decimal;
use axum::{
    extract::FromRequestParts,
    http::{header, request::Parts},
};
use serde::Deserialize;
use utoipa::{IntoParams, ToSchema};

use crate::{query::Query, response::ErrorResponse};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, ToSchema)]
pub enum Language {
    #[default]
    #[serde(rename = "en")]
    English,
    #[serde(rename = "fr")]
    French,
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct LanguageQuery {
    /// Overrides the preferred language for labels and file names. Defaults to English when no supported
    /// language is requested. Recorded values keep their original wording.
    #[param(inline, nullable = false)]
    language: Option<Language>,
}

struct Preference {
    language: Language,
    quality: Decimal,
}

impl Preference {
    fn parse(range: &str) -> Option<Self> {
        let (tag, quality) = match range.split_once(';') {
            None => (range, Decimal::ONE),
            Some((tag, weight)) => {
                let (name, value) = weight.trim().split_once('=')?;

                if !name.eq_ignore_ascii_case("q") {
                    return None;
                }

                (tag, value.parse::<Decimal>().ok()?)
            }
        };

        if quality <= Decimal::ZERO || quality > Decimal::ONE {
            return None;
        }

        let primary = tag.trim().split('-').next()?;

        let language = if primary.eq_ignore_ascii_case("fr") {
            Language::French
        } else if primary.eq_ignore_ascii_case("en") {
            Language::English
        } else {
            return None;
        };

        Some(Self { language, quality })
    }
}

impl Language {
    pub fn text(self, english: &'static str, french: &'static str) -> &'static str {
        match self {
            Self::English => english,
            Self::French => french,
        }
    }
}

impl<S: Send + Sync> FromRequestParts<S> for Language {
    type Rejection = ErrorResponse;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        let Query(options) = Query::<LanguageQuery>::from_request_parts(parts, state).await?;

        if let Some(language) = options.language {
            return Ok(language);
        }

        let preferred = parts
            .headers
            .get_all(header::ACCEPT_LANGUAGE)
            .iter()
            .filter_map(|header| header.to_str().ok())
            .flat_map(|languages| languages.split(','))
            .filter_map(Preference::parse)
            .reduce(|first, next| if next.quality > first.quality { next } else { first });

        Ok(preferred.map(|preference| preference.language).unwrap_or_default())
    }
}
