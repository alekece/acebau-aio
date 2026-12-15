use sqlx::error::ErrorKind;
use thiserror::Error as ThisError;

use crate::{
    IsolationLevel,
    models::{
        EnvironmentError, OfferError, ProductVariantError, ProductVersionError, ProductVersionOptionError,
        RecipeLineError, ReferentialEntryError, ReferentialError,
    },
    types::{CodeError, FileNameError, NonBlankError, NonNegativeError, PercentageError, PositiveError, RatingError},
};

/// A database operation that failed.
#[derive(Debug, ThisError)]
pub enum Error {
    #[error("cannot connect to the database")]
    Connect(#[source] sqlx::Error),
    #[error("cannot migrate the database")]
    Migrate(#[source] sqlx::migrate::MigrateError),
    /// No record has the requested identifier.
    #[error("the record does not exist")]
    NotFound,
    /// A write would refer to a record that does not exist, or to an entry of another referential than its field
    /// takes.
    #[error("the record referred to does not exist")]
    UnknownReference,
    /// A write would give a record the name of another record of its kind; for a machine model its brand and name,
    /// for a filament its brand, kind and colour, and for a product its category, collection and name.
    #[error("another record has this name")]
    NameTaken,
    /// A write would give an entry the code of another entry of its referential, or a product the code of another
    /// product.
    #[error("another record has this code")]
    CodeTaken,
    /// A write would give a printed piece version a second print profile for one machine model and nozzle diameter.
    #[error("the version has a profile for this machine model and nozzle diameter")]
    ProfileTaken,
    /// A write would give a product variant the values another variant of its version takes.
    #[error("another variant of the version takes these values")]
    VariantTaken,
    /// A write would give a product variant the SKU of another variant of its version.
    #[error("another variant of the version has this SKU")]
    SkuTaken,
    /// A write would add a file to a product version while it already belongs to one.
    #[error("the file already belongs to a product version")]
    FileTaken,
    /// A write would change the unit of a material while offers or recipe lines count quantities in it.
    #[error("quantities are counted in the material's unit")]
    UnitInUse,
    /// A value refused by its type, or an entity refused by one of its rules.
    #[error(transparent)]
    InvalidValue(Box<dyn std::error::Error + Send + Sync>),
    /// Work that needs the isolation level `required` would join a transaction running at the weaker `actual`.
    #[error("the work needs the isolation level {required:?}, but its transaction runs at {actual:?}")]
    IsolationLevel {
        required: IsolationLevel,
        actual: IsolationLevel,
    },
    /// Any other failed query, or a stored value its type refuses.
    #[error("database query failed")]
    Query(#[source] sqlx::Error),
}

impl Error {
    /// The error a write violating the constraint `constraint` of kind `kind` makes, none for a violation no write
    /// is expected to make.
    fn from_violation(kind: &ErrorKind, constraint: &str) -> Option<Self> {
        let error = match (kind, constraint) {
            (
                ErrorKind::UniqueViolation,
                "environments_name_key"
                | "machine_models_brand_name_key"
                | "machines_nickname_key"
                | "referentials_name_key"
                | "referential_entries_referential_id_name_key"
                | "suppliers_name_key"
                | "materials_name_key"
                | "filaments_brand_kind_id_colour_key"
                | "printed_pieces_reference_key"
                | "products_category_id_collection_id_name_key"
                | "products_unnamed",
            ) => Self::NameTaken,
            (ErrorKind::UniqueViolation, "referential_entries_referential_id_code_key" | "products_code_key") => {
                Self::CodeTaken
            }
            (ErrorKind::UniqueViolation, "print_profiles_machine_model_nozzle_key") => Self::ProfileTaken,
            (ErrorKind::UniqueViolation, "product_variants_sku_key") => Self::SkuTaken,
            (ErrorKind::UniqueViolation, "product_version_files_pkey") => Self::FileTaken,
            (ErrorKind::ForeignKeyViolation, "offers_material_unit_fkey" | "recipe_lines_material_unit_fkey") => {
                Self::UnitInUse
            }
            (ErrorKind::ForeignKeyViolation, _) => Self::UnknownReference,
            _ => return None,
        };

        Some(error)
    }
}

/// A failed query: the error of its domain for a constraint violation a write is expected to make, a failed query
/// otherwise.
impl From<sqlx::Error> for Error {
    fn from(error: sqlx::Error) -> Self {
        error
            .as_database_error()
            .and_then(|database_error| Self::from_violation(&database_error.kind(), database_error.constraint()?))
            .unwrap_or(Self::Query(error))
    }
}

impl From<NonBlankError> for Error {
    fn from(error: NonBlankError) -> Self {
        Self::InvalidValue(Box::new(error))
    }
}

impl From<NonNegativeError> for Error {
    fn from(error: NonNegativeError) -> Self {
        Self::InvalidValue(Box::new(error))
    }
}

impl From<PercentageError> for Error {
    fn from(error: PercentageError) -> Self {
        Self::InvalidValue(Box::new(error))
    }
}

impl From<RatingError> for Error {
    fn from(error: RatingError) -> Self {
        Self::InvalidValue(Box::new(error))
    }
}

impl From<PositiveError> for Error {
    fn from(error: PositiveError) -> Self {
        Self::InvalidValue(Box::new(error))
    }
}

impl From<EnvironmentError> for Error {
    fn from(error: EnvironmentError) -> Self {
        Self::InvalidValue(Box::new(error))
    }
}

impl From<OfferError> for Error {
    fn from(error: OfferError) -> Self {
        Self::InvalidValue(Box::new(error))
    }
}

impl From<ProductVersionError> for Error {
    fn from(error: ProductVersionError) -> Self {
        Self::InvalidValue(Box::new(error))
    }
}

impl From<ProductVariantError> for Error {
    fn from(error: ProductVariantError) -> Self {
        Self::InvalidValue(Box::new(error))
    }
}

impl From<ProductVersionOptionError> for Error {
    fn from(error: ProductVersionOptionError) -> Self {
        Self::InvalidValue(Box::new(error))
    }
}

impl From<RecipeLineError> for Error {
    fn from(error: RecipeLineError) -> Self {
        Self::InvalidValue(Box::new(error))
    }
}

impl From<CodeError> for Error {
    fn from(error: CodeError) -> Self {
        Self::InvalidValue(Box::new(error))
    }
}

impl From<ReferentialError> for Error {
    fn from(error: ReferentialError) -> Self {
        Self::InvalidValue(Box::new(error))
    }
}

impl From<ReferentialEntryError> for Error {
    fn from(error: ReferentialEntryError) -> Self {
        Self::InvalidValue(Box::new(error))
    }
}

impl From<FileNameError> for Error {
    fn from(error: FileNameError) -> Self {
        Self::InvalidValue(Box::new(error))
    }
}

#[cfg(test)]
mod tests {
    use std::mem::discriminant;

    use sqlx::{
        PgPool,
        error::ErrorKind::{ForeignKeyViolation, UniqueViolation},
    };

    use super::*;

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn each_violation_a_write_may_make_is_an_error_of_its_domain(pool: PgPool) {
        let names = [
            "environments_name_key",
            "machine_models_brand_name_key",
            "machines_nickname_key",
            "referentials_name_key",
            "referential_entries_referential_id_name_key",
            "suppliers_name_key",
            "materials_name_key",
            "filaments_brand_kind_id_colour_key",
            "printed_pieces_reference_key",
            "products_category_id_collection_id_name_key",
            "products_unnamed",
        ];
        let codes = ["referential_entries_referential_id_code_key", "products_code_key"];
        let units = ["offers_material_unit_fkey", "recipe_lines_material_unit_fkey"];

        for (kind, constraints, expected) in [
            (UniqueViolation, &names[..], Error::NameTaken),
            (UniqueViolation, &codes, Error::CodeTaken),
            (
                UniqueViolation,
                &["print_profiles_machine_model_nozzle_key"],
                Error::ProfileTaken,
            ),
            (UniqueViolation, &["product_variants_sku_key"], Error::SkuTaken),
            (UniqueViolation, &["product_version_files_pkey"], Error::FileTaken),
            (ForeignKeyViolation, &units, Error::UnitInUse),
            (
                ForeignKeyViolation,
                &["offers_supplier_id_fkey"],
                Error::UnknownReference,
            ),
        ] {
            for constraint in constraints {
                let exists: bool = sqlx::query_scalar(
                    "SELECT EXISTS (SELECT FROM pg_constraint WHERE conname = $1) \
                     OR EXISTS (SELECT FROM pg_class WHERE relname = $1 AND relkind = 'i')",
                )
                .bind(constraint)
                .fetch_one(&pool)
                .await
                .unwrap();

                assert!(exists, "{constraint} exists");
                assert_eq!(
                    Error::from_violation(&kind, constraint).map(|error| discriminant(&error)),
                    Some(discriminant(&expected)),
                    "{constraint}"
                );
            }
        }
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn an_unexpected_violation_is_a_failed_query(pool: PgPool) {
        let taken_name = sqlx::query("INSERT INTO suppliers (name) VALUES ('Atelier Nord'), ('Atelier Nord')")
            .execute(&pool)
            .await
            .unwrap_err();
        let second_builtin = sqlx::query("INSERT INTO referentials (builtin, shape) VALUES ('collection', 'code')")
            .execute(&pool)
            .await
            .unwrap_err();

        assert!(matches!(Error::from(taken_name), Error::NameTaken));
        assert!(matches!(Error::from(second_builtin), Error::Query(_)));
    }
}
