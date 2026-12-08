//! Exact quantities and money, each carrying its unit in its type.
//!
//! A quantity holds a [`Decimal`] in the smallest unit of its dimension; a ratio uses the smallest numerator unit
//! over the largest denominator unit. Converting from another unit therefore only multiplies and never loses
//! precision. Each quantity serializes as a decimal string in its own unit, and only deserializes from one.

pub use rust_decimal::Decimal;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

mod decimal_string {
    use super::*;

    pub fn serialize<S>(value: &Decimal, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str(&value.to_string())
    }

    pub fn deserialize<'de, D>(deserializer: D) -> Result<Decimal, D::Error>
    where
        D: Deserializer<'de>,
    {
        let value = String::deserialize(deserializer)?;

        Decimal::from_str_exact(&value).map_err(serde::de::Error::custom)
    }
}

/// Defines a quantity type over a [`Decimal`] in its own unit, with its constructor, accessor and serde format,
/// and with the `utoipa` feature, its OpenAPI schema: a decimal string described by `$doc` with `$example`.
macro_rules! quantity {
    (#[doc = $doc:literal] $name:ident, example = $example:literal) => {
        #[doc = $doc]
        #[derive(Debug, Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
        #[serde(transparent)]
        pub struct $name(#[serde(with = "decimal_string")] Decimal);

        impl $name {
            /// The quantity of `value` in the type's own unit.
            pub const fn new(value: Decimal) -> Self {
                Self(value)
            }

            /// The quantity's value in the type's own unit.
            pub const fn value(self) -> Decimal {
                self.0
            }
        }

        #[cfg(feature = "utoipa")]
        impl utoipa::PartialSchema for $name {
            fn schema() -> utoipa::openapi::RefOr<utoipa::openapi::schema::Schema> {
                utoipa::openapi::ObjectBuilder::new()
                    .schema_type(utoipa::openapi::schema::Type::String)
                    .format(Some(utoipa::openapi::SchemaFormat::Custom("decimal".to_owned())))
                    .description(Some($doc.trim()))
                    .examples([$example])
                    .into()
            }
        }

        #[cfg(feature = "utoipa")]
        impl utoipa::ToSchema for $name {}
    };
}

quantity!(
    /// A dimensionless share, such as a utilization rate: 0.35 for 35 %.
    Fraction,
    example = "0.35"
);

quantity!(
    /// A power, such as a printer's average draw, in watts.
    Power,
    example = "200"
);

quantity!(
    /// A price of energy, in euros per kilowatt-hour.
    PricePerEnergy,
    example = "0.18"
);

quantity!(
    /// A price of time, in euros per hour.
    PricePerHour,
    example = "20"
);

quantity!(
    /// A price over a year, such as yearly fixed costs, in euros per year.
    PricePerYear,
    example = "5400"
);

quantity!(
    /// A length of time, such as a printer's lifetime in printing hours, in seconds.
    Time,
    example = "78840000"
);

#[cfg(test)]
mod tests {
    use rust_decimal::dec;

    use super::*;

    #[test]
    fn quantities_serialize_as_exact_decimal_strings() {
        let price = PricePerEnergy::new(dec!(0.1));

        assert_eq!(serde_json::to_string(&price).unwrap(), r#""0.1""#);
        assert_eq!(serde_json::from_str::<PricePerEnergy>(r#""0.1""#).unwrap(), price);
        assert!(serde_json::from_str::<PricePerEnergy>("0.1").is_err());
        assert!(serde_json::from_str::<PricePerEnergy>(r#""1.00000000000000000000000000001""#).is_err());
    }
}
