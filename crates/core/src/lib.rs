//! Calculations of the Acebau back office that span its data model without touching the database, such as what an
//! hour of printing on a machine costs. They take plain `acebau-unit` values, never stored records.
//!
//! The `serde` feature reads and writes their types, and the `utoipa` feature describes them in OpenAPI documents.

mod machine;
mod settings;

pub use crate::{
    machine::{LifetimeStatus, MachineInputs},
    settings::{LifetimeWarning, OverheadFactor, SettingError},
};
