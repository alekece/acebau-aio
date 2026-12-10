use thiserror::Error;

use crate::{Decimal, Unit};

/// Why a text is not a quantity.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ParseQuantityError {
    #[error("`{0}` does not start with a number")]
    MissingNumber(String),
    #[error("`{0}` is not an exact decimal number")]
    InvalidNumber(String),
    #[error("`{0}` has no unit of {1}")]
    MissingUnit(String, &'static str),
    #[error("`{0}` cannot be stored exactly")]
    Inexact(String),
    #[error("`{symbol}` is not a unit of {dimension}: expected {expected}")]
    UnknownUnit {
        symbol: String,
        dimension: &'static str,
        expected: String,
    },
}

/// A quantity as text: a number followed by the symbols of its units.
pub(crate) struct QuantityText<'a> {
    text: &'a str,
    pub(crate) value: Decimal,
    symbols: &'a str,
}

impl<'a> QuantityText<'a> {
    /// Splits `text` into its number and its symbols, which may be separated by whitespace.
    pub(crate) fn parse(text: &'a str) -> Result<Self, ParseQuantityError> {
        let text = text.trim();

        let number_end = text
            .find(|character: char| !(character.is_ascii_digit() || matches!(character, '.' | '-' | '+')))
            .unwrap_or(text.len());

        let (number, symbols) = text.split_at(number_end);

        if number.is_empty() {
            return Err(ParseQuantityError::MissingNumber(text.to_owned()));
        }

        let value =
            Decimal::from_str_exact(number).map_err(|_| ParseQuantityError::InvalidNumber(number.to_owned()))?;

        Ok(Self {
            text,
            value,
            symbols: symbols.trim_start(),
        })
    }

    /// The symbol written in this text, for a metric.
    pub(crate) fn symbol(&self) -> &str {
        self.symbols
    }

    /// The numerator and denominator symbols of a ratio written in this text, with `1` standing for a numerator
    /// without symbol; absent without a `/`.
    pub(crate) fn ratio(&self) -> Option<(&str, &str)> {
        let (numerator, denominator) = self.symbols.split_once('/')?;

        match numerator {
            "1" => Some(("", denominator)),
            numerator => Some((numerator, denominator)),
        }
    }

    /// The error for a text whose quantity cannot be stored exactly.
    pub(crate) fn inexact(&self) -> ParseQuantityError {
        ParseQuantityError::Inexact(self.text.to_owned())
    }

    /// The error for a text missing its unit of `U`.
    pub(crate) fn missing_unit<U: Unit>(&self) -> ParseQuantityError {
        ParseQuantityError::MissingUnit(self.text.to_owned(), U::NAME)
    }

    /// The unit of `U` written `symbol`, part of this text.
    pub(crate) fn unit<U: Unit>(&self, symbol: &str) -> Result<U, ParseQuantityError> {
        if let Some(unit) = U::from_symbol(symbol) {
            return Ok(unit);
        }

        if symbol.is_empty() {
            return Err(self.missing_unit::<U>());
        }

        let symbols: Vec<_> = U::UNITS.iter().filter_map(|unit| unit.symbol()).collect();

        let expected = match symbols.as_slice() {
            [] => "no unit".to_owned(),
            symbols => format!("one of {}", symbols.join(", ")),
        };

        Err(ParseQuantityError::UnknownUnit {
            symbol: symbol.to_owned(),
            dimension: U::NAME,
            expected,
        })
    }
}
