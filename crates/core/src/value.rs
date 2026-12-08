use std::fmt;

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Why a value was rejected.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum ValueError {
    #[error("the name is blank")]
    BlankName,
    #[error("the name contains a NUL character")]
    NulInName,
    #[error("the value is out of its range")]
    OutOfRange,
    #[error("the value is not an exact decimal number")]
    NotADecimal,
}

/// A record's name, without surrounding spaces. Not blank, and without NUL characters, which PostgreSQL text
/// cannot hold.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(try_from = "String"))]
#[cfg_attr(feature = "sqlx", derive(sqlx::Type), sqlx(transparent))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct Name(String);

impl Name {
    /// Validates `name` once its surrounding spaces are dropped.
    pub fn new(name: &str) -> Result<Self, ValueError> {
        let name = name.trim();

        if name.is_empty() {
            return Err(ValueError::BlankName);
        }

        if name.contains('\0') {
            return Err(ValueError::NulInName);
        }

        Ok(Self(name.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for Name {
    type Error = ValueError;

    fn try_from(name: String) -> Result<Self, Self::Error> {
        Self::new(&name)
    }
}

impl fmt::Display for Name {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

/// A quantity that is at least zero, such as a price.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize), serde(transparent))]
#[cfg_attr(feature = "sqlx", derive(sqlx::Type), sqlx(transparent, no_pg_array))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct NonNegative<T>(T);

impl<T: PartialOrd + Default> NonNegative<T> {
    pub fn new(quantity: T) -> Result<Self, ValueError> {
        if quantity < T::default() {
            return Err(ValueError::OutOfRange);
        }

        Ok(Self(quantity))
    }
}

impl<T: Copy> NonNegative<T> {
    pub fn get(self) -> T {
        self.0
    }
}

// Not `#[serde(try_from = "T")]`: a generic `TryFrom<T> for NonNegative<T>` conflicts with the standard library's
// blanket implementation.
#[cfg(feature = "serde")]
impl<'de, T: Deserialize<'de> + PartialOrd + Default> Deserialize<'de> for NonNegative<T> {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Self::new(T::deserialize(deserializer)?).map_err(serde::de::Error::custom)
    }
}

/// A quantity that is above zero, such as a machine's power.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize), serde(transparent))]
#[cfg_attr(feature = "sqlx", derive(sqlx::Type), sqlx(transparent, no_pg_array))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct Positive<T>(T);

impl<T: PartialOrd + Default> Positive<T> {
    pub fn new(quantity: T) -> Result<Self, ValueError> {
        if quantity <= T::default() {
            return Err(ValueError::OutOfRange);
        }

        Ok(Self(quantity))
    }
}

impl<T: Copy> Positive<T> {
    pub fn get(self) -> T {
        self.0
    }
}

// Not `#[serde(try_from = "T")]`, as for `NonNegative`.
#[cfg(feature = "serde")]
impl<'de, T: Deserialize<'de> + PartialOrd + Default> Deserialize<'de> for Positive<T> {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Self::new(T::deserialize(deserializer)?).map_err(serde::de::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use acebau_unit::{Power, PricePerTime};
    use rust_decimal::dec;

    use super::*;

    #[test]
    fn names_are_trimmed_and_neither_blank_nor_holding_nul() {
        assert_eq!(Name::new("  Local Lorient ").unwrap().as_str(), "Local Lorient");
        assert_eq!(Name::new(" \t "), Err(ValueError::BlankName));
        assert_eq!(Name::new("Local\0Lorient"), Err(ValueError::NulInName));
    }

    #[test]
    fn non_negative_quantities_reject_negative_ones() {
        assert_eq!(
            NonNegative::new(PricePerTime::default()).unwrap().get(),
            PricePerTime::default()
        );
        assert_eq!(
            NonNegative::new(PricePerTime::new(dec!(-0.01))),
            Err(ValueError::OutOfRange)
        );
    }

    #[test]
    fn positive_quantities_reject_zero_and_negative_ones() {
        assert_eq!(
            Positive::new(Power::new(dec!(0.1))).unwrap().get(),
            Power::new(dec!(0.1))
        );

        for watts in [dec!(0), dec!(-1)] {
            assert_eq!(Positive::new(Power::new(watts)), Err(ValueError::OutOfRange));
        }
    }
}
