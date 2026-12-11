//! The field types that hold only valid values.

mod code;
mod cost_factor;
mod email;
mod file_name;
mod lifetime_warning;
mod non_negative;
mod percentage;
mod phone_number;
mod positive;
mod setting_error;
mod shade;
mod string;

pub use crate::types::{
    code::{Code, CodeError},
    cost_factor::CostFactor,
    email::{Email, EmailError},
    file_name::{FileName, FileNameError},
    lifetime_warning::LifetimeWarning,
    non_negative::{NonNegative, NonNegativeError},
    percentage::{Percentage, PercentageError},
    phone_number::{PhoneNumber, PhoneNumberError},
    positive::{Positive, PositiveError},
    setting_error::SettingError,
    shade::{Shade, ShadeError},
    string::{NonBlank, NonBlankError},
};
