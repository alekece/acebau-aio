//! The records the database stores: environments, machine models, machines, the referentials fields pick from and
//! their entries, suppliers, materials, filaments, products with their versions, their files, their options and their
//! variants with their recipes, what they cost to make and the margins they leave, the shared settings, the metadata of files, and printed
//! pieces with the versions of their model.
//!
//! Each field is a type that holds only valid values, checked when it is built or deserialized with the `serde`
//! feature. Database constraints keep stored values valid, so records are read without being checked again.

mod builtin_referential;
mod environment;
mod figures;
mod filament;
mod file;
mod machine;
mod machine_model;
mod manufacturing_cost;
mod material;
mod offer;
mod print_profile;
mod printed_piece;
mod printed_piece_version;
mod product;
mod product_variant;
mod product_version;
mod product_version_file;
mod product_version_option;
mod recipe_line;
mod referential;
mod referential_entry;
mod settings;
mod supplier;

pub use crate::models::{
    builtin_referential::{
        Builtin, BuiltinReferential, Collections, FilamentKinds, FileTypes, MaterialCategories, ProductCategories,
    },
    environment::{Environment, EnvironmentError, EnvironmentId, EnvironmentPatch},
    figures::{Margin, Span, VariantFigures, VersionFigures},
    filament::{Filament, FilamentId, FilamentPatch, NewFilament},
    file::{File, FileId, FilePatch},
    machine::{LifetimeStatus, Machine, MachineFilter, MachineId, MachineMetadata, MachinePatch, MachineState},
    machine_model::{MachineModel, MachineModelId, MachineModelPatch},
    manufacturing_cost::{CostSplit, ManufacturingCost, RecipeLineCost, VariantCost},
    material::{Material, MaterialId, MaterialKind, MaterialPatch, MaterialUnit, NewMaterial},
    offer::{
        ItemOffers, NewFilamentOffer, NewOffer, Offer, OfferError, OfferFilter, OfferId, OfferItem, OfferPatch,
        UnitPrice,
    },
    print_profile::{
        CurrentProfiles, MachineModelPrintProfile, NewPrintProfile, PrintProfile, PrintProfileFilter, PrintProfileId,
        PrintProfilePatch,
    },
    printed_piece::{NewPrintedPiece, PrintedPiece, PrintedPieceId, PrintedPieceMetadata, PrintedPiecePatch},
    printed_piece_version::{
        NewPrintedPieceVersion, PrintedPieceVersion, PrintedPieceVersionFilter, PrintedPieceVersionId,
        PrintedPieceVersionPatch,
    },
    product::{NewProduct, Product, ProductId, ProductPatch},
    product_variant::{
        MadeSku, MadeSkuQuery, NewProductVariant, ProductVariant, ProductVariantCopy, ProductVariantError,
        ProductVariantFilter, ProductVariantId, ProductVariantPatch, ProductVariantValue, SkuPreview,
    },
    product_version::{
        NewProductVersion, ProductVersion, ProductVersionError, ProductVersionFilter, ProductVersionId,
        ProductVersionPatch, ResellerDivider,
    },
    product_version_file::{
        NewProductVersionFile, ProductVersionFile, ProductVersionFileFilter, ProductVersionFilePatch,
    },
    product_version_option::{
        NewProductVersionOption, ProductVersionOption, ProductVersionOptionError, ProductVersionOptionFilter,
        ProductVersionOptionId, ProductVersionOptionPatch,
    },
    recipe_line::{
        NewRecipeLine, RecipeElement, RecipeLine, RecipeLineError, RecipeLineFilter, RecipeLineId, RecipeLinePatch,
    },
    referential::{
        NewReferential, Referential, ReferentialError, ReferentialId, ReferentialKind, ReferentialMetadata,
        ReferentialPatch, ReferentialShape,
    },
    referential_entry::{
        AnyReferential, NewReferentialEntry, ReferentialEntry, ReferentialEntryError, ReferentialEntryFilter,
        ReferentialEntryId, ReferentialEntryMetadata, ReferentialEntryPatch, ReferentialEntryRef,
        ReferentialEntryShape, ReferentialEntryUse,
    },
    settings::{
        PreferredDurationUnit, PreferredLengthUnit, PreferredMassUnit, PreferredPowerUnit, Settings, SettingsPatch,
        ShownCost,
    },
    supplier::{Supplier, SupplierId, SupplierPatch},
};
