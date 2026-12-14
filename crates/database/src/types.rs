//! The field types that hold only valid values.

mod code;
mod email;
mod file_name;
mod non_negative;
mod percentage;
mod phone_number;
mod positive;
mod quantity;
mod shade;
mod string;

pub use crate::types::{
    code::{Abbreviation, Code, CodeError},
    email::{Email, EmailError},
    file_name::{FileName, FileNameError},
    non_negative::{NonNegative, NonNegativeError},
    percentage::{Percentage, PercentageError},
    phone_number::{PhoneNumber, PhoneNumberError},
    positive::{Positive, PositiveError},
    quantity::{Quantity, QuantityError},
    shade::{Shade, ShadeError},
    string::{NonBlank, NonBlankError},
};
