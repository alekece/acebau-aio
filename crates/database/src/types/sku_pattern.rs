use derive_more::Display;
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use sqlx::{Database, Decode, Encode, Type, encode::IsNull, error::BoxDynError};
use thiserror::Error;

use crate::TryFromSql;

/// Why text is not a SKU pattern.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum SkuPatternError {
    #[error("the SKU pattern is blank")]
    Blank,
    /// A NUL character, which text cannot hold.
    #[error("the SKU pattern contains a NUL character")]
    Nul,
    /// Text in braces, or after a brace left open, that names no part of a SKU.
    #[error("the SKU pattern has the unknown part {0:?}")]
    UnknownPart(String),
}

/// A part of a SKU, written in braces in a SKU pattern.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SkuPart {
    /// The code of the product's collection, `{collection}`.
    Collection,
    /// The code of the product's category, `{category}`.
    Category,
    /// The code of the product's name, `{name}`.
    Name,
    /// The codes of the variant's values in the order of the options, joined by dashes, `{options}`.
    Options,
}

/// A piece of a SKU pattern: text kept as it is, or a part.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SkuSegment<'a> {
    Text(&'a str),
    Part(SkuPart),
}

/// The pattern SKUs are made from, such as `{collection}-{category}-{name}-{options}`: text that is not blank, holds
/// no NUL character, and in which each part in braces names a [`SkuPart`]. Building or deserializing one trims its
/// surrounding whitespace; one read from the database keeps the stored text exactly.
#[derive(Debug, Display, Clone, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(try_from = "String"))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct SkuPattern(String);

impl SkuPart {
    /// The part named `name` in braces.
    fn named(name: &str) -> Option<Self> {
        match name {
            "collection" => Some(Self::Collection),
            "category" => Some(Self::Category),
            "name" => Some(Self::Name),
            "options" => Some(Self::Options),
            _ => None,
        }
    }
}

impl SkuPattern {
    /// Validates `text` once its surrounding whitespace is dropped.
    pub fn new(text: &str) -> Result<Self, SkuPatternError> {
        Self::try_from_sql(text.trim().to_owned())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The SKU this pattern makes when each part has the code `code` gives it, empty for a part without one: each
    /// part becomes its code and the text around stays, except that an empty part leaves out its separator, so the
    /// SKU has no doubled, leading or trailing run of characters other than letters and digits where it stands.
    pub fn fill(&self, code: impl Fn(SkuPart) -> String) -> String {
        let is_separator = |character: char| !character.is_alphanumeric();
        let mut sku = String::new();
        let mut after_empty_part = false;
        let mut end_of_last_code = 0;

        #[expect(clippy::expect_used, reason = "the pattern was validated when built")]
        for segment in Self::segments(&self.0).expect("the pattern is valid") {
            match segment {
                SkuSegment::Text(text) => {
                    let text = if after_empty_part && (sku.is_empty() || sku.ends_with(is_separator)) {
                        text.trim_start_matches(is_separator)
                    } else {
                        text
                    };

                    after_empty_part &= text.is_empty();
                    sku.push_str(text);
                }
                SkuSegment::Part(part) => {
                    let code = code(part);

                    after_empty_part = code.is_empty();
                    sku.push_str(&code);

                    if !after_empty_part {
                        end_of_last_code = sku.len();
                    }
                }
            }
        }

        if after_empty_part {
            sku.truncate(sku.trim_end_matches(is_separator).len().max(end_of_last_code));
        }

        sku
    }

    /// The pieces of `text`, in order. Fails with [`SkuPatternError::UnknownPart`] when a part in braces, or the text
    /// after a brace left open, names no part.
    fn segments(text: &str) -> Result<Vec<SkuSegment<'_>>, SkuPatternError> {
        let mut texts_from_brace = text.split('{');
        let mut segments: Vec<_> = texts_from_brace.next().map(SkuSegment::Text).into_iter().collect();

        for text_from_brace in texts_from_brace {
            let (part_name, text_after_part) = text_from_brace
                .split_once('}')
                .ok_or_else(|| SkuPatternError::UnknownPart(text_from_brace.to_owned()))?;

            let part = SkuPart::named(part_name).ok_or_else(|| SkuPatternError::UnknownPart(part_name.to_owned()))?;

            segments.extend([SkuSegment::Part(part), SkuSegment::Text(text_after_part)]);
        }

        Ok(segments)
    }
}

impl Default for SkuPattern {
    fn default() -> Self {
        Self("{collection}-{category}-{name}-{options}".to_owned())
    }
}

impl TryFromSql for SkuPattern {
    type Sql = String;
    type Error = SkuPatternError;

    fn try_from_sql(text: String) -> Result<Self, SkuPatternError> {
        if text.trim().is_empty() {
            return Err(SkuPatternError::Blank);
        }

        if text.contains('\0') {
            return Err(SkuPatternError::Nul);
        }

        Self::segments(&text)?;

        Ok(Self(text))
    }
}

impl TryFrom<String> for SkuPattern {
    type Error = SkuPatternError;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        Self::new(&text)
    }
}

impl<DB: Database> Type<DB> for SkuPattern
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

impl<'q, DB: Database> Encode<'q, DB> for SkuPattern
where
    String: Encode<'q, DB>,
{
    fn encode_by_ref(&self, buffer: &mut DB::ArgumentBuffer) -> Result<IsNull, BoxDynError> {
        self.0.encode_by_ref(buffer)
    }
}

impl<'r, DB: Database> Decode<'r, DB> for SkuPattern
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

    /// The SKU `pattern` makes with the codes `codes` of the collection, the category, the name and the options.
    fn fill(pattern: &str, [collection, category, name, options]: [&str; 4]) -> String {
        SkuPattern::new(pattern).unwrap().fill(|part| {
            match part {
                SkuPart::Collection => collection,
                SkuPart::Category => category,
                SkuPart::Name => name,
                SkuPart::Options => options,
            }
            .to_owned()
        })
    }

    #[test]
    fn patterns_are_trimmed_not_blank_and_name_only_known_parts() {
        assert_eq!(SkuPattern::new(" AC/{name} ").unwrap().as_str(), "AC/{name}");
        assert_eq!(SkuPattern::new("AC").unwrap().as_str(), "AC");
        assert_eq!(
            SkuPattern::default().as_str(),
            "{collection}-{category}-{name}-{options}"
        );

        assert_eq!(SkuPattern::new(" "), Err(SkuPatternError::Blank));
        assert_eq!(SkuPattern::new("AC\0{name}"), Err(SkuPatternError::Nul));
        assert_eq!(
            SkuPattern::new("{name}-{size}"),
            Err(SkuPatternError::UnknownPart("size".to_owned()))
        );
        assert_eq!(
            SkuPattern::new("{Name}"),
            Err(SkuPatternError::UnknownPart("Name".to_owned()))
        );
        assert_eq!(SkuPattern::new("{}"), Err(SkuPatternError::UnknownPart(String::new())));
        assert_eq!(
            SkuPattern::new("{name"),
            Err(SkuPatternError::UnknownPart("name".to_owned()))
        );
    }

    #[test]
    fn parts_become_their_codes_and_the_text_around_stays() {
        let codes = ["VAL", "LAM", "NOV", "M-CA"];

        assert_eq!(
            fill("{collection}-{category}-{name}-{options}", codes),
            "VAL-LAM-NOV-M-CA"
        );
        assert_eq!(fill("AC/{category}/{options}", codes), "AC/LAM/M-CA");
        assert_eq!(fill("{name}{options}.x", codes), "NOVM-CA.x");
        assert_eq!(fill("AC", codes), "AC");
    }

    #[test]
    fn an_empty_part_leaves_out_its_separator() {
        let pattern = "{collection}-{category}-{name}-{options}";

        assert_eq!(fill(pattern, ["", "LAM", "NOV", "M"]), "LAM-NOV-M");
        assert_eq!(fill(pattern, ["VAL", "", "NOV", "M"]), "VAL-NOV-M");
        assert_eq!(fill(pattern, ["VAL", "LAM", "", ""]), "VAL-LAM");
        assert_eq!(fill(pattern, ["VAL", "LAM", "NOV+", ""]), "VAL-LAM-NOV+");
        assert_eq!(fill(pattern, ["", "", "", ""]), "");
        assert_eq!(fill("AC/{category}/{options}", ["", "", "", "M"]), "AC/M");
        assert_eq!(fill("AC/{category}/{options}", ["", "LAM", "", ""]), "AC/LAM");
    }

    #[test]
    fn stored_patterns_are_kept_exactly() {
        assert_eq!(
            SkuPattern::try_from_sql(" {name} ".to_owned()).unwrap().as_str(),
            " {name} "
        );
        assert_eq!(
            SkuPattern::try_from_sql("{size}".to_owned()),
            Err(SkuPatternError::UnknownPart("size".to_owned()))
        );
    }
}
