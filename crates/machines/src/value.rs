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
    #[error("the value is negative")]
    Negative,
    #[error("the value is not above zero")]
    NotPositive,
    #[error("the utilization rate is not above 0 and at most 1")]
    UtilizationOutOfRange,
    #[error("the overhead factor is below 1")]
    OverheadBelowOne,
    #[error("the lifetime warning is not above 0 and at most 1")]
    LifetimeWarningOutOfRange,
    #[error("the value is not an exact decimal number")]
    NotADecimal,
}

/// A record's name, without surrounding spaces. Not blank, and without NUL characters, which PostgreSQL text
/// cannot hold.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(try_from = "String"))]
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
pub struct NonNegative<Q>(Q);

impl<Q: PartialOrd + Default> NonNegative<Q> {
    pub fn new(quantity: Q) -> Result<Self, ValueError> {
        if quantity < Q::default() {
            return Err(ValueError::Negative);
        }

        Ok(Self(quantity))
    }
}

impl<Q: Copy> NonNegative<Q> {
    pub fn get(self) -> Q {
        self.0
    }
}

/// A quantity that is above zero, such as a machine's power.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Positive<Q>(Q);

impl<Q: PartialOrd + Default> Positive<Q> {
    pub fn new(quantity: Q) -> Result<Self, ValueError> {
        if quantity <= Q::default() {
            return Err(ValueError::NotPositive);
        }

        Ok(Self(quantity))
    }
}

impl<Q: Copy> Positive<Q> {
    pub fn get(self) -> Q {
        self.0
    }
}

/// Reads and writes a bounded quantity as the quantity it wraps, validating it when read.
macro_rules! bounded_quantity_impls {
    ($($bounded:ident),+) => {
        #[cfg(feature = "serde")]
        mod serde_impls {
            use serde::{Deserialize, Deserializer, Serialize, Serializer, de::Error};

            use super::{$($bounded),+};

            $(
                impl<Q: Serialize> Serialize for $bounded<Q> {
                    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                        self.0.serialize(serializer)
                    }
                }

                impl<'de, Q: Deserialize<'de> + PartialOrd + Default> Deserialize<'de> for $bounded<Q> {
                    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                        Self::new(Q::deserialize(deserializer)?).map_err(D::Error::custom)
                    }
                }
            )+
        }

        #[cfg(feature = "sqlx")]
        mod sqlx_impls {
            use sqlx::{Database, Decode, Type, error::BoxDynError};

            use super::{$($bounded),+};

            $(
                impl<Q: Type<DB>, DB: Database> Type<DB> for $bounded<Q> {
                    fn type_info() -> DB::TypeInfo {
                        Q::type_info()
                    }

                    fn compatible(type_info: &DB::TypeInfo) -> bool {
                        Q::compatible(type_info)
                    }
                }

                impl<'r, Q, DB> Decode<'r, DB> for $bounded<Q>
                where
                    Q: Decode<'r, DB> + PartialOrd + Default,
                    DB: Database,
                {
                    fn decode(value: DB::ValueRef<'r>) -> Result<Self, BoxDynError> {
                        Ok(Self::new(Q::decode(value)?)?)
                    }
                }
            )+
        }
    };
}

bounded_quantity_impls!(NonNegative, Positive);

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
            Err(ValueError::Negative)
        );
    }

    #[test]
    fn positive_quantities_reject_zero_and_negative_ones() {
        assert_eq!(
            Positive::new(Power::new(dec!(0.1))).unwrap().get(),
            Power::new(dec!(0.1))
        );

        for watts in [dec!(0), dec!(-1)] {
            assert_eq!(Positive::new(Power::new(watts)), Err(ValueError::NotPositive));
        }
    }
}
