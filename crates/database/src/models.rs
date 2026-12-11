//! The records the database stores: environments, machine models, machines, the values of the lists fields pick
//! from, suppliers, materials and the shared settings.
//!
//! Each field is a type that holds only valid values, checked when it is built or deserialized with the `serde`
//! feature. Database constraints keep stored values valid, so records are read without being checked again.

mod environment;
mod list;
mod machine;
mod machine_model;
mod material;
mod offer;
mod settings;
mod supplier;

pub use crate::models::{
    environment::{Environment, EnvironmentError, EnvironmentId, EnvironmentPatch},
    list::{
        AnyList, Collections, FileTypes, List, ListKind, ListSummary, ListValue, ListValueError, ListValueId,
        ListValueMetadata, ListValuePatch, ListValueRef, ListValueUse, MaterialCategories, NewListValue,
        ProductCategories,
    },
    machine::{LifetimeStatus, Machine, MachineFilter, MachineId, MachineMetadata, MachinePatch, MachineState},
    machine_model::{MachineModel, MachineModelId, MachineModelPatch},
    material::{Material, MaterialId, MaterialKind, MaterialPatch, MaterialUnit, NewMaterial},
    offer::{Offer, OfferFilter, OfferId, OfferPatch, OfferPrice, OfferPriceFilter, UnitPrice},
    settings::{
        CostFactor, LifetimeWarning, PreferredDurationUnit, PreferredLengthUnit, PreferredMassUnit, PreferredPowerUnit,
        SettingError, Settings, SettingsPatch, SettingsRepository, ShownCost, TargetMargin,
    },
    supplier::{Supplier, SupplierId, SupplierPatch},
};
