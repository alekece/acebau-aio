//! The records the database stores: environments for now, and later models and machines.
//!
//! Each field is a type that holds only valid values, checked when it is built or deserialized with the `serde`
//! feature. Database constraints keep stored values valid, so records are read without being checked again.

mod apply;
mod entity;
mod environment;
mod record;
mod validated;

pub use crate::models::{
    apply::Apply,
    entity::Entity,
    environment::{Environment, EnvironmentId, EnvironmentPatch},
    record::Record,
    validated::Validated,
};
