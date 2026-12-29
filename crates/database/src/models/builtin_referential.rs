//! The referentials the application defines, as values and as types for the fields that take entries of one of them
//! only.

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

/// A referential the application defines; there is no other.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, sqlx::Type)]
#[sqlx(type_name = "builtin_referential", rename_all = "snake_case")]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "snake_case"))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema), schema(rename_all = "snake_case"))]
pub enum BuiltinReferential {
    /// The collections of products, each entry with a code.
    Collection,
    /// The categories of products, each entry with a code.
    ProductCategory,
    /// The categories of materials.
    MaterialCategory,
    /// The kinds of filament, such as PLA Matte.
    FilamentKind,
    /// The types of product files, such as a notice.
    FileType,
    /// Where the customer placed an order.
    SalesChannel,
    /// How a purchase or collection was paid.
    PaymentMethod,
}

/// A built-in referential whose entries a field takes, such as the material categories.
pub trait Builtin: Send + Sync + Unpin + 'static {
    /// Which referential it is.
    const REFERENTIAL: BuiltinReferential;
}

/// The collections of products.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Collections;

/// The categories of products.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ProductCategories;

/// The categories of materials.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MaterialCategories;

/// The kinds of filament.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FilamentKinds;

/// The types of product files.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FileTypes;

impl Builtin for Collections {
    const REFERENTIAL: BuiltinReferential = BuiltinReferential::Collection;
}

impl Builtin for ProductCategories {
    const REFERENTIAL: BuiltinReferential = BuiltinReferential::ProductCategory;
}

impl Builtin for MaterialCategories {
    const REFERENTIAL: BuiltinReferential = BuiltinReferential::MaterialCategory;
}

impl Builtin for FilamentKinds {
    const REFERENTIAL: BuiltinReferential = BuiltinReferential::FilamentKind;
}

impl Builtin for FileTypes {
    const REFERENTIAL: BuiltinReferential = BuiltinReferential::FileType;
}
