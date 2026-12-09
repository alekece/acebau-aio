//! The records the database stores: environments, models and machines.
//!
//! Each field is a type that holds only valid values, checked when it is built or deserialized with the `serde`
//! feature. Database constraints keep stored values valid, so records are read without being checked again.

mod environment;
mod machine;
mod model;

pub use crate::models::{
    environment::{Environment, EnvironmentError, EnvironmentId, EnvironmentPatch},
    machine::{Machine, MachineId, MachineOwner, MachinePatch, MachineState},
    model::{Model, ModelId, ModelPatch},
};
