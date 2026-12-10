//! The field types that hold only valid values.

mod code;
mod non_negative;
mod percentage;
mod positive;
mod string;

pub use crate::types::{
    code::{Code, CodeError},
    non_negative::{NonNegative, NonNegativeError},
    percentage::{Percentage, PercentageError},
    positive::{Positive, PositiveError},
    string::{NonBlank, NonBlankError},
};
