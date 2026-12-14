use std::str::FromStr;

use acebau_unit::Decimal;
use derive_more::{Deref, Display};
use thiserror::Error;

/// Why a text is not a quantity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("a quantity is an exact decimal number")]
pub struct QuantityError;

/// An exact amount of an item counted in the item's own unit, such as 10 for a 10 m roll of a material counted in
/// metres. Read from and written as the exact decimal it holds, such as `10`.
#[derive(Debug, Deref, Display, Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, sqlx::Type)]
#[sqlx(transparent, no_pg_array)]
#[cfg_attr(
    feature = "serde",
    derive(serde_with::DeserializeFromStr, serde_with::SerializeDisplay)
)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema), schema(value_type = acebau_unit::Fraction))]
pub struct Quantity(Decimal);

impl Quantity {
    pub const fn new(amount: Decimal) -> Self {
        Self(amount)
    }
}

impl FromStr for Quantity {
    type Err = QuantityError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Decimal::from_str_exact(text).map(Self).map_err(|_| QuantityError)
    }
}

#[cfg(test)]
mod tests {
    use rust_decimal::dec;

    use super::*;

    #[test]
    fn a_quantity_reads_an_exact_decimal_only() {
        assert_eq!("12.5".parse(), Ok(Quantity::new(dec!(12.5))));
        assert_eq!(Quantity::new(dec!(12.50)).to_string(), "12.50", "it keeps its digits");

        for text in ["", "ten", "1e3", "0.12345678901234567890123456789"] {
            assert_eq!(text.parse::<Quantity>(), Err(QuantityError), "{text}");
        }
    }
}
