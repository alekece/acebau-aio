//! The records the database stores: environments, machine models, machines, the values of the lists fields pick
//! from and suppliers.
//!
//! Each field is a type that holds only valid values, checked when it is built or deserialized with the `serde`
//! feature. Database constraints keep stored values valid, so records are read without being checked again.

mod environment;
mod list_value;
mod machine;
mod machine_model;
mod supplier;

pub use crate::models::{
    environment::{Environment, EnvironmentError, EnvironmentId, EnvironmentPatch},
    list_value::{
        ListKind, ListValue, ListValueError, ListValueFilter, ListValueId, ListValueMetadata, ListValuePatch,
        ListValueUse, ListValueUseFilter,
    },
    machine::{
        LifetimeStatus, LifetimeWarning, Machine, MachineFilter, MachineId, MachineMetadata, MachinePatch,
        MachineState, OverheadFactor, SettingError,
    },
    machine_model::{MachineModel, MachineModelId, MachineModelPatch},
    supplier::{Supplier, SupplierId, SupplierPatch},
};
