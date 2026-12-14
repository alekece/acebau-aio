//! The field types that hold only valid values.

mod code;
mod email;
mod file_name;
mod non_negative;
mod percentage;
mod phone_number;
mod positive;
mod rating;
mod shade;
mod string;
mod web_address;

pub use crate::types::{
    code::{Abbreviation, Code, CodeError},
    email::{Email, EmailError},
    file_name::{FileName, FileNameError},
    non_negative::{NonNegative, NonNegativeError},
    percentage::{Percentage, PercentageError},
    phone_number::{PhoneNumber, PhoneNumberError},
    positive::{Positive, PositiveError},
    rating::{Rating, RatingError},
    shade::{Shade, ShadeError},
    string::{NonBlank, NonBlankError},
    web_address::{WebAddress, WebAddressError},
};
