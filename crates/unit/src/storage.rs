//! The format shared by every quantity outside the program: an exact decimal string of its value in its storage
//! unit.

#[cfg(feature = "serde")]
use serde::{Deserialize, Deserializer, Serializer};
#[cfg(feature = "utoipa")]
use utoipa::openapi::{
    ObjectBuilder, RefOr, SchemaFormat,
    schema::{Schema, Type},
};

use crate::Decimal;

#[cfg(feature = "serde")]
pub fn serialize<S: Serializer>(value: Decimal, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.collect_str(&value)
}

/// Reads a decimal string, rejecting one that a [`Decimal`] cannot hold exactly.
#[cfg(feature = "serde")]
pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Decimal, D::Error> {
    let value = String::deserialize(deserializer)?;

    Decimal::from_str_exact(&value).map_err(serde::de::Error::custom)
}

/// Describes a quantity stored in `unit`, which may be empty for a dimensionless one.
#[cfg(feature = "utoipa")]
pub fn schema(unit: &str) -> RefOr<Schema> {
    let description = match unit {
        "" => "An exact decimal number, without unit.".to_owned(),
        unit => format!("An exact decimal number, in {unit}."),
    };

    ObjectBuilder::new()
        .schema_type(Type::String)
        .format(Some(SchemaFormat::Custom("decimal".to_owned())))
        .description(Some(description))
        .examples(["0.5"])
        .into()
}
