//! The field types that hold only valid values.

mod code;
mod email;
mod non_negative;
mod percentage;
mod phone_number;
mod positive;
mod shade;
mod string;

pub use crate::types::{
    code::{Code, CodeError},
    email::{Email, EmailError},
    non_negative::{NonNegative, NonNegativeError},
    percentage::{Percentage, PercentageError},
    phone_number::{PhoneNumber, PhoneNumberError},
    positive::{Positive, PositiveError},
    shade::{Shade, ShadeError},
    string::{NonBlank, NonBlankError},
};
