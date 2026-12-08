//! Machines, their models and the environments they run in.
//!
//! Each field is a type that holds only valid values, checked when it is built, deserialized with the `serde`
//! feature or read from the database with the `sqlx` feature.

mod environment;
mod model;
mod value;

pub use crate::{
    environment::{Environment, Utilization},
    model::Model,
    value::{Name, NonNegative, Positive, ValueError},
};
