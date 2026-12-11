//! The built-in referentials as types, for the fields that take entries of one of them only.

use crate::models::BuiltinReferential;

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
