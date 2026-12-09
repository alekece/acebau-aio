//! The business rules of the Acebau back office: the environments machines run in, and later their models and
//! the machines themselves.
//!
//! Each field is a type that holds only valid values, checked when it is built or deserialized with the `serde`
//! feature. The `sqlx` feature reads and writes them in PostgreSQL, whose constraints keep stored values valid.

mod environment;
mod value;

pub use crate::{
    environment::{Environment, EnvironmentChangeset, EnvironmentId, NewEnvironment, Utilization},
    value::{Name, NonNegative, ValueError},
};
