//! The records the database stores: environments, machine models, machines, the referentials fields pick from and
//! their entries, suppliers, materials, filaments, products with their versions, their files, their options and their
//! variants with their recipes, the shared settings, the metadata of files, and printed pieces with the versions of
//! their model.
//!
//! Each field is a type that holds only valid values, checked when it is built or deserialized with the `serde`
//! feature. Database constraints keep stored values valid, so records are read without being checked again.

mod bank_movement;
mod builtin_referential;
mod business_settings;
mod ca3;
mod declaration;
mod environment;
mod filament;
mod file;
mod financial_document;
mod invoice;
mod machine;
mod machine_model;
mod material;
mod offer;
pub mod payout;
mod print_profile;
mod printed_piece;
mod printed_piece_version;
mod product;
mod product_variant;
mod product_version;
mod product_version_file;
mod product_version_option;
mod purchase;
mod receipt;
mod recipe_line;
mod referential;
mod referential_entry;
mod sale;
mod settings;
pub mod stock;
mod supplier;

#[cfg(feature = "utoipa")]
pub use crate::models::referential_entry::schema::ReferentialEntryRef as ReferentialEntryRefSchema;
pub use crate::models::{
    bank_movement::{BankCategory, BankClassification, BankMovement, BankMovementFilter, BankMovementId, BankTransfer},
    builtin_referential::{
        Builtin, BuiltinReferential, Collections, FilamentKinds, FileTypes, MaterialCategories, ProductCategories,
    },
    business_settings::{
        ActivityCategory, ActivityUsage, BusinessSettings, BusinessSettingsPatch, FiscalCategory, VatLiability,
    },
    ca3::{
        Ca3, Ca3Activity, Ca3Calculation, Ca3CreditBox, Ca3Estimate, Ca3Field, Ca3Filing, Ca3FilingWarning, Ca3Invoice,
        Ca3Line, Ca3PurchaseActivity, Ca3PurchaseBox, Ca3PurchaseField, Ca3PurchaseIssue, Ca3PurchaseLine,
        Ca3Purchases, Ca3SaleInput, Ca3SaleIssue, Ca3SaleIssueKind, Ca3Sales, Ca3SalesBox, Ca3SalesField,
        Ca3SalesIssue, Ca3Selection, Ca3Unit, Ca3Warning, UnresolvedPurchase, UnresolvedSale,
    },
    declaration::{
        ActivityTurnover, Authority, CategoryTurnover, Declaration, DeclarationDetail, DeclarationId, DeclarationMonth,
        DeclarationStatus, DeclaredFigure, Deduction, Filing, MissingSetting, PreparedDeclarations, ReceiptPreview,
        Settlement, SupportingLines, UrssafCharges,
    },
    environment::{Environment, EnvironmentError, EnvironmentId, EnvironmentPatch},
    filament::{Filament, FilamentId, FilamentPatch, NewFilament},
    file::{File, FileField, FileId, FilePatch, FileType},
    financial_document::{DocumentPurpose, FinancialDocument},
    invoice::{
        CreditNote, Invoice, InvoiceAmounts, InvoiceAmountsInput, InvoiceCollection, InvoiceId, InvoiceLine,
        InvoicePayment, InvoiceReceipt, IssuedInvoice,
    },
    machine::{LifetimeStatus, Machine, MachineFilter, MachineId, MachineMetadata, MachinePatch, MachineState},
    machine_model::{MachineModel, MachineModelId, MachineModelPatch},
    material::{Material, MaterialId, MaterialKind, MaterialPatch, MaterialUnit, NewMaterial},
    offer::{
        ItemOffers, NewFilamentOffer, NewOffer, Offer, OfferError, OfferFilter, OfferId, OfferItem, OfferPatch,
        UnitPrice,
    },
    print_profile::{
        CurrentProfiles, NewPrintProfile, PrintProfile, PrintProfileFilter, PrintProfileId, PrintProfilePatch,
    },
    printed_piece::{NewPrintedPiece, PrintedPiece, PrintedPieceId, PrintedPieceMetadata, PrintedPiecePatch},
    printed_piece_version::{
        NewPrintedPieceVersion, PrintedPieceVersion, PrintedPieceVersionFilter, PrintedPieceVersionId,
        PrintedPieceVersionPatch,
    },
    product::{NewProduct, Product, ProductId, ProductPatch},
    product_variant::{
        NewProductVariant, ProductVariant, ProductVariantContext, ProductVariantCopy, ProductVariantError,
        ProductVariantFilter, ProductVariantId, ProductVariantPatch, ProductVariantValue, SkuPreview,
    },
    product_version::{
        NewProductVersion, ProductVersion, ProductVersionError, ProductVersionFilter, ProductVersionId,
        ProductVersionMetadata, ProductVersionPatch, ResellerDivider,
    },
    product_version_file::{
        NewProductVersionFile, ProductVersionFile, ProductVersionFileFilter, ProductVersionFilePatch,
    },
    product_version_option::{
        NewProductVersionOption, ProductVersionOption, ProductVersionOptionError, ProductVersionOptionFilter,
        ProductVersionOptionId, ProductVersionOptionPatch, ProductVersionOptionsExt,
    },
    purchase::{
        PaidPurchase, Purchase, PurchaseAmounts, PurchaseBook, PurchaseBreakdown, PurchaseCorrection, PurchaseEntry,
        PurchaseEstimate, PurchaseFilter, PurchaseId, PurchaseTotals, VatBox, VatStatus,
    },
    receipt::{Receipt, ReceiptBook, ReceiptCorrection, ReceiptEntry, ReceiptFilter, ReceiptId, ReceiptTotals},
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
        ReferentialEntryShape,
    },
    sale::{Sale, SaleFacts, SaleFactsPatch, SaleReview, SaleSource, ServiceVatTiming, Supply, ZeroVatReason},
    settings::{
        PreferredDurationUnit, PreferredLengthUnit, PreferredMassUnit, PreferredPowerUnit, Settings, SettingsPatch,
        ShownCost,
    },
    supplier::{Supplier, SupplierId, SupplierPatch},
};
