use std::collections::HashSet;

use derive_more::Display;
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use sqlx::postgres::{PgHasArrayType, PgTypeInfo};

use crate::types::{Code, NonBlank, NonBlankError, SkuPart, SkuPattern};

/// The SKU of a product variant, such as `VAL-LAM-NOV-M-CA`: text that is not blank and holds no NUL character.
#[derive(Debug, Display, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, sqlx::Type)]
#[sqlx(transparent, no_pg_array)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(transparent))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema), schema(value_type = String))]
pub struct Sku(NonBlank);

/// Builds the SKU a pattern makes from the codes of a product and of a variant's values, optionally numbered to
/// differ from SKUs already taken.
#[derive(Debug, Clone)]
pub struct SkuBuilder<'a> {
    pattern: &'a SkuPattern,
    collection: Option<Code>,
    category: Option<Code>,
    name: Option<Code>,
    values: Vec<Code>,
    taken: Option<&'a HashSet<Sku>>,
}

impl Sku {
    /// Validates `text` once its surrounding whitespace is dropped.
    pub fn new(text: &str) -> Result<Self, NonBlankError> {
        NonBlank::new(text).map(Self)
    }

    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }
}

impl PgHasArrayType for Sku {
    fn array_type_info() -> PgTypeInfo {
        String::array_type_info()
    }

    fn array_compatible(type_info: &PgTypeInfo) -> bool {
        String::array_compatible(type_info)
    }
}

impl<'a> SkuBuilder<'a> {
    /// A builder of the SKUs `pattern` makes, every code empty until set.
    pub fn new(pattern: &'a SkuPattern) -> Self {
        Self {
            pattern,
            collection: None,
            category: None,
            name: None,
            values: Vec::new(),
            taken: None,
        }
    }

    /// The code of the product's collection, none when it has none.
    pub fn collection(mut self, code: Option<Code>) -> Self {
        self.collection = code;
        self
    }

    /// The code of the product's category, none when it has none.
    pub fn category(mut self, code: Option<Code>) -> Self {
        self.category = code;
        self
    }

    /// The code of the product's name, none when it has none.
    pub fn name(mut self, code: Option<Code>) -> Self {
        self.name = code;
        self
    }

    /// The codes of the variant's values, in the order of the options.
    pub fn values(mut self, codes: impl IntoIterator<Item = Code>) -> Self {
        self.values = codes.into_iter().collect();
        self
    }

    /// Makes the SKU differ from those of `taken`: when it is among them, it is followed by a dash and the smallest
    /// number from 2 that is not.
    pub fn numbered(mut self, taken: &'a HashSet<Sku>) -> Self {
        self.taken = Some(taken);
        self
    }

    /// The SKU the pattern makes from the codes, each part without a code left out with its separator, the options
    /// being the codes of the values joined by dashes; none when it is blank.
    pub fn build(&self) -> Option<Sku> {
        let text = self.pattern.fill(|part| match part {
            SkuPart::Collection => self.collection.as_ref().map(Code::to_string).unwrap_or_default(),
            SkuPart::Category => self.category.as_ref().map(Code::to_string).unwrap_or_default(),
            SkuPart::Name => self.name.as_ref().map(Code::to_string).unwrap_or_default(),
            SkuPart::Options => self.values.iter().map(Code::to_string).collect::<Vec<_>>().join("-"),
        });

        let sku = Sku::new(&text).ok()?;

        let Some(taken) = self.taken.filter(|taken| taken.contains(&sku)) else {
            return Some(sku);
        };

        let numbered = (2u64..)
            .filter_map(|number| Sku::new(&format!("{sku}-{number}")).ok())
            .find(|candidate| !taken.contains(candidate))
            .unwrap_or(sku);

        Some(numbered)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn code(text: &str) -> Code {
        Code::new(text).unwrap()
    }

    fn sku(text: &str) -> Sku {
        Sku::new(text).unwrap()
    }

    #[test]
    fn a_sku_joins_the_codes_of_its_parts_leaving_out_the_empty_ones() {
        let pattern = SkuPattern::default();

        let builder = SkuBuilder::new(&pattern)
            .collection(Some(code("VAL")))
            .category(Some(code("LAM")))
            .values([code("M"), code("CA")]);

        assert_eq!(builder.build(), Some(sku("VAL-LAM-M-CA")));
        assert_eq!(
            builder.clone().name(Some(code("NOV"))).values([]).build(),
            Some(sku("VAL-LAM-NOV"))
        );
        assert_eq!(SkuBuilder::new(&pattern).build(), None, "a blank SKU is none");
        assert_eq!(
            SkuBuilder::new(&SkuPattern::new("AC/{options}").unwrap()).build(),
            Some(sku("AC"))
        );
    }

    #[test]
    fn a_numbered_sku_takes_the_smallest_number_from_2_not_taken() {
        let pattern = SkuPattern::new("{collection}-{category}").unwrap();

        let builder = SkuBuilder::new(&pattern)
            .collection(Some(code("VAL")))
            .category(Some(code("LAM")));

        let none_taken = HashSet::new();
        let others_taken = HashSet::from([sku("VAL-LAM-2"), sku("VAL")]);
        let taken = HashSet::from([sku("VAL-LAM"), sku("VAL-LAM-2"), sku("VAL-LAM-4")]);

        assert_eq!(builder.clone().numbered(&none_taken).build(), Some(sku("VAL-LAM")));
        assert_eq!(
            builder.clone().numbered(&others_taken).build(),
            Some(sku("VAL-LAM")),
            "a SKU no one has stays as it is"
        );
        assert_eq!(builder.clone().numbered(&taken).build(), Some(sku("VAL-LAM-3")));
        assert_eq!(
            builder.build(),
            Some(sku("VAL-LAM")),
            "without numbering, a taken SKU stays"
        );
        assert_eq!(SkuBuilder::new(&pattern).numbered(&taken).build(), None);
    }
}
