//! The business rules of the Acebau back office: the environments machines run in, their models, the machines
//! themselves and what an hour of printing on each costs.
//!
//! Each field is a type that holds only valid values, checked when it is built or deserialized with the `serde`
//! feature. The `sqlx` feature reads and writes them in PostgreSQL, whose constraints keep stored values valid.

mod environment;
mod machine;
mod model;
mod settings;
mod value;

pub use crate::{
    environment::{Environment, EnvironmentChangeset, EnvironmentId, NewEnvironment, Utilization},
    machine::{
        LifetimeStatus, Machine, MachineChangeset, MachineId, MachineReport, MachineSetup, MachineState, NewMachine,
    },
    model::{Model, ModelChangeset, ModelId, NewModel},
    settings::{LifetimeWarning, MachineSettings, OverheadFactor},
    value::{Name, NonNegative, Positive, ValueError},
};

/// A stored business type, with the types that create and change it.
pub trait Record {
    /// The identifier the database gives a record.
    type Id;
    /// The fields of a record to create.
    type New;
    /// The fields of a record to change; those left out keep their value.
    type Changeset;

    fn id(&self) -> Self::Id;
}
