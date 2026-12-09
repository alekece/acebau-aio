//! The records the database stores: environments and models for now, and later machines.
//!
//! Each field is a type that holds only valid values, checked when it is built or deserialized with the `serde`
//! feature. Database constraints keep stored values valid, so records are read without being checked again.

mod environment;
mod model;

pub use crate::models::{
    environment::{Environment, EnvironmentError, EnvironmentId, EnvironmentPatch},
    model::{Model, ModelId, ModelPatch},
};
