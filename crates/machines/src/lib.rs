//! Machines, their models and the environments they run in, and what an hour of printing on each machine costs.
//!
//! Each field is a type that holds only valid values, checked when it is built, deserialized with the `serde`
//! feature or read from the database with the `sqlx` feature.

mod environment;
mod machine;
mod model;
mod settings;
mod value;

pub use crate::{
    environment::{Environment, Utilization},
    machine::{LifetimeStatus, Machine, MachineReport, MachineSetup, MachineState},
    model::Model,
    settings::{LifetimeWarning, MachineSettings, OverheadFactor},
    value::{Name, NonNegative, Positive, ValueError},
};
