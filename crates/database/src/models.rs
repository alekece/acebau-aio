//! The records the database stores: environments, machine models, machines, the referentials fields pick from and
//! their entries, suppliers, materials, filaments, the shared settings, the metadata of files, and printed pieces
//! with the versions of their model.
//!
//! Each field is a type that holds only valid values, checked when it is built or deserialized with the `serde`
//! feature. Database constraints keep stored values valid, so records are read without being checked again.

mod environment;
mod filament;
mod file;
mod machine;
mod machine_model;
mod material;
mod offer;
mod printed_piece;
mod referential;
mod referential_entry;
mod settings;
mod supplier;

pub use crate::models::{
    environment::{Environment, EnvironmentError, EnvironmentId, EnvironmentPatch},
    filament::{Filament, FilamentBrand, FilamentColour, FilamentId, FilamentPatch, NewFilament},
    file::{File, FileId, FilePatch},
    machine::{LifetimeStatus, Machine, MachineFilter, MachineId, MachineMetadata, MachinePatch, MachineState},
    machine_model::{MachineModel, MachineModelId, MachineModelPatch},
    material::{Material, MaterialId, MaterialKind, MaterialPatch, MaterialUnit, NewMaterial},
    offer::{Offer, OfferError, OfferFilter, OfferId, OfferItem, OfferPatch, OfferPrice, OfferPriceFilter, UnitPrice},
    printed_piece::{
        NewPrintedPiece, NewPrintedPieceVersion, PrintedPiece, PrintedPieceId, PrintedPieceMetadata, PrintedPiecePatch,
        PrintedPieceVersion, PrintedPieceVersionFilter, PrintedPieceVersionId, PrintedPieceVersionPatch,
    },
    referential::{
        Builtin, BuiltinReferential, Collections, FilamentKinds, FileTypes, MaterialCategories, ProductCategories,
        Referential, ReferentialError, ReferentialId, ReferentialKind, ReferentialMetadata, ReferentialPatch,
        ReferentialShape,
    },
    referential_entry::{
        AnyReferential, Entry, EntryError, EntryFilter, EntryId, EntryMetadata, EntryPatch, EntryRef, EntryShape,
        EntryUse, NewEntry,
    },
    settings::{
        CostFactor, LifetimeWarning, PreferredDurationUnit, PreferredLengthUnit, PreferredMassUnit, PreferredPowerUnit,
        SettingError, Settings, SettingsPatch, ShownCost, TargetMargin,
    },
    supplier::{Supplier, SupplierId, SupplierPatch},
};
