//! The records the database stores: environments, machine models, machines, the values of the lists fields pick
//! from, suppliers and materials.
//!
//! Each field is a type that holds only valid values, checked when it is built or deserialized with the `serde`
//! feature. Database constraints keep stored values valid, so records are read without being checked again.

mod environment;
mod list;
mod machine;
mod machine_model;
mod material;
mod supplier;

/// The OpenAPI descriptions of the types generic over a list.
#[cfg(feature = "utoipa")]
pub use crate::models::list::schema as list_schema;
pub use crate::models::{
    environment::{Environment, EnvironmentError, EnvironmentId, EnvironmentPatch},
    list::{
        Collections, FileTypes, List, ListKind, ListSummary, ListValue, ListValueError, ListValueId, ListValueMetadata,
        ListValuePatch, ListValueRef, ListValueUse, MaterialCategories, NewListValue, ProductCategories,
    },
    machine::{
        LifetimeStatus, LifetimeWarning, Machine, MachineFilter, MachineId, MachineMetadata, MachinePatch,
        MachineState, OverheadFactor, SettingError,
    },
    machine_model::{MachineModel, MachineModelId, MachineModelPatch},
    material::{Material, MaterialId, MaterialKind, MaterialPatch, MaterialUnit, NewMaterial},
    supplier::{Supplier, SupplierId, SupplierPatch},
};
