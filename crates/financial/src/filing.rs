//! Figures printed on French monthly returns, in whole euros.

mod ca3;
mod urssaf;

use std::collections::BTreeMap;

use acebau_unit::Decimal;
pub use ca3::Ca3Format;
use time::{Date, Month};
pub use urssaf::{UrssafError, UrssafFormat};

use crate::pdf::{Pdf, PdfOptions};

/// A proposed transcription. A print date or a payment date is never a filing date.
#[derive(Debug)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct FilingPreview {
    pub period: Date,
    pub filing_date: Option<Date>,
    #[cfg_attr(feature="utoipa",schema(value_type=String))]
    pub amount: Decimal,
    #[cfg_attr(feature="utoipa",schema(value_type=BTreeMap<String, String>))]
    pub figures: BTreeMap<String, Decimal>,
    #[cfg_attr(feature="utoipa",schema(value_type=Option<String>))]
    pub social_contributions: Option<Decimal>,
    #[cfg_attr(feature="utoipa",schema(value_type=Option<String>))]
    pub training: Option<Decimal>,
    #[cfg_attr(feature="utoipa",schema(value_type=Option<String>))]
    pub versement_liberatoire: Option<Decimal>,
}

/// A format for reading a monthly return.
pub trait FilingFormat {
    /// The document containing the filed figures.
    type Document;

    /// Returns the printed values for review, or None for an unsupported or inconsistent return.
    fn parse(document: &Self::Document) -> Option<FilingPreview>;
}

impl FilingPreview {
    /// Reads only the supported CA3 printout or monthly Urssaf receipt.
    /// Missing labels, ambiguous totals and unsupported layouts yield no suggestion.
    #[must_use]
    pub fn parse(bytes: &[u8]) -> Option<Self> {
        let pdf = Pdf::load_with_options(
            bytes,
            PdfOptions {
                max_pages: 2,
                ..PdfOptions::default()
            },
        )
        .ok()?;

        Ca3Format::parse(&pdf).or_else(|| UrssafFormat::parse(&pdf))
    }

    /// Whether this is a CA3 rather than an Urssaf return.
    #[must_use]
    pub fn is_ca3(&self) -> bool {
        self.figures.contains_key("A1")
    }

    fn period(raw: &str) -> Option<Date> {
        let (month, year) = raw.split_once(' ')?;
        let names = [
            "janvier",
            "février",
            "mars",
            "avril",
            "mai",
            "juin",
            "juillet",
            "août",
            "septembre",
            "octobre",
            "novembre",
            "décembre",
        ];
        let name = month.to_lowercase();
        let index = names.iter().position(|&s| s == name)?;
        let month = Month::try_from(u8::try_from(index + 1).ok()?).ok()?;
        Date::from_calendar_date(year.parse().ok()?, month, 1).ok()
    }

    fn euros(raw: &str) -> Option<Decimal> {
        let mut groups = raw.split_whitespace();
        let first = groups.next()?;
        if !first.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        groups.try_fold(first.parse::<Decimal>().ok()?, |sum, group| {
            if group.len() != 3 || !group.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            sum.checked_mul(Decimal::from(1000))?.checked_add(group.parse().ok()?)
        })
    }

    fn after<'a>(lines: &'a [String], label: &str) -> Option<&'a [String]> {
        let mut hits = lines.iter().enumerate().filter(|(_, s)| s.as_str() == label);
        let (i, _) = hits.next()?;
        hits.next().is_none().then_some(&lines[i + 1..])
    }
}

#[cfg(test)]
fn lines(text: &str) -> Vec<String> {
    text.lines().map(str::to_owned).collect()
}
