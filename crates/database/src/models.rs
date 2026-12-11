//! The records the database stores: environments, machine models, machines, the values of the lists fields pick
//! from, suppliers, materials and filaments.
//!
//! Each field is a type that holds only valid values, checked when it is built or deserialized with the `serde`
//! feature. Database constraints keep stored values valid, so records are read without being checked again.

mod environment;
mod filament;
mod list;
mod machine;
mod machine_model;
mod material;
mod offer;
mod supplier;

pub use crate::models::{
    environment::{Environment, EnvironmentError, EnvironmentId, EnvironmentPatch},
    filament::{Filament, FilamentBrand, FilamentColour, FilamentId, FilamentPatch, NewFilament},
    list::{
        AnyList, Collections, FilamentKinds, FileTypes, List, ListKind, ListSummary, ListValue, ListValueError,
        ListValueId, ListValueMetadata, ListValuePatch, ListValueRef, ListValueUse, MaterialCategories, NewListValue,
        ProductCategories,
    },
    machine::{
        LifetimeStatus, LifetimeWarning, Machine, MachineFilter, MachineId, MachineMetadata, MachinePatch,
        MachineState, OverheadFactor, SettingError,
    },
    machine_model::{MachineModel, MachineModelId, MachineModelPatch},
    material::{Material, MaterialId, MaterialKind, MaterialPatch, MaterialUnit, NewMaterial},
    offer::{Offer, OfferError, OfferFilter, OfferId, OfferItem, OfferPatch, OfferPrice, OfferPriceFilter, UnitPrice},
    supplier::{Supplier, SupplierId, SupplierPatch},
};
