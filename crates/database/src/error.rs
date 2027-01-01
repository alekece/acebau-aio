use derive_more::Display;
use sqlx::error::ErrorKind;
use thiserror::Error as ThisError;

use crate::{
    IsolationLevel, ReplacementError,
    models::{
        EnvironmentError, OfferError, ProductVariantError, ProductVersionError, ProductVersionOptionError,
        RecipeLineError, ReferentialEntryError, ReferentialError, stock::StockError,
    },
    types::{CodeError, FileNameError, NonBlankError, NonNegativeError, PercentageError, PositiveError, RatingError},
};

const SERIALIZATION_FAILURE: &str = "40001";
const DEADLOCK_DETECTED: &str = "40P01";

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
    ForeignKeyViolation,
    /// A write would duplicate a value that must stay unique, of the kind it carries.
    #[error("{0}")]
    UniqueViolation(UniqueViolationKind),
    /// A write would change a material's unit while quantities are held in it.
    #[error("quantities are counted in the material's unit")]
    UnitInUse,
    /// The database rolled back conflicting work. Retrying may succeed.
    #[error("the work collided with another transaction and was undone")]
    TransactionConflict,
    /// A value refused by its type, or an entity refused by one of its rules.
    #[error(transparent)]
    InvalidValue(Box<dyn std::error::Error + Send + Sync>),
    /// A movement would break a stock rule.
    #[error(transparent)]
    Stock(#[from] StockError),
    /// A change to a recipe line breaks one of its rules.
    #[error(transparent)]
    RecipeLine(RecipeLineError),
    /// The replacement given to a deletion cannot take the deleted item's place, or the deletion needs one.
    #[error(transparent)]
    Replacement(ReplacementError),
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

/// Which value a write would duplicate.
#[derive(Debug, Display, Clone, Copy, PartialEq, Eq)]
pub enum UniqueViolationKind {
    /// The name of another record of its kind; for a machine model its brand and name, for a filament its brand,
    /// kind and colour, and for a product its category, collection and name.
    #[display("another record has this name")]
    Name,
    /// The code of another entry of its referential, or of another product.
    #[display("another record has this code")]
    Code,
    /// A printed piece version's print profile for one machine model and nozzle diameter.
    #[display("the version has a profile for this machine model and nozzle diameter")]
    Profile,
    /// The values another variant of a product version takes.
    #[display("another variant of the version takes these values")]
    VariantValues,
    /// The SKU of another variant of a product version.
    #[display("another variant of the version has this SKU")]
    Sku,
    /// A file that already belongs to a product version.
    #[display("the file already belongs to a product version")]
    File,
    /// The element of another line of a variant's recipe: its material, or its printed piece version and filament.
    #[display("another line of the variant's recipe has this element")]
    RecipeElement,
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
            ) => Self::UniqueViolation(UniqueViolationKind::Name),
            (ErrorKind::UniqueViolation, "referential_entries_referential_id_code_key" | "products_code_key") => {
                Self::UniqueViolation(UniqueViolationKind::Code)
            }
            (ErrorKind::UniqueViolation, "print_profiles_machine_model_nozzle_key") => {
                Self::UniqueViolation(UniqueViolationKind::Profile)
            }
            (ErrorKind::UniqueViolation, "product_variants_sku_key") => Self::UniqueViolation(UniqueViolationKind::Sku),
            (ErrorKind::UniqueViolation, "product_version_files_product_version_id_file_id_key") => {
                Self::UniqueViolation(UniqueViolationKind::File)
            }
            (
                ErrorKind::UniqueViolation,
                "recipe_lines_material_key" | "recipe_lines_printed_piece_version_filament_key",
            ) => Self::UniqueViolation(UniqueViolationKind::RecipeElement),
            (
                ErrorKind::UniqueViolation,
                "bank_movements_receipt_id_key"
                | "bank_movements_purchase_id_key"
                | "bank_movements_declaration_id_key"
                | "bank_movements_payout_id_key",
            ) => Self::InvalidValue("payment already matched".into()),
            (ErrorKind::ForeignKeyViolation, "offers_material_unit_fkey" | "recipe_lines_material_unit_fkey") => {
                Self::UnitInUse
            }
            (ErrorKind::ForeignKeyViolation, _) => Self::ForeignKeyViolation,
            _ => return None,
        };

        Some(error)
    }
}

/// A failed query: [`Error::TransactionConflict`] when the database undid it after a conflict, the error of its domain for a
/// constraint violation a write is expected to make, a failed query otherwise.
impl From<sqlx::Error> for Error {
    fn from(error: sqlx::Error) -> Self {
        if error.as_database_error().is_some_and(|database_error| {
            matches!(
                database_error.code().as_deref(),
                Some(DEADLOCK_DETECTED | SERIALIZATION_FAILURE)
            )
        }) {
            return Self::TransactionConflict;
        }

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
        Self::RecipeLine(error)
    }
}

impl From<ReplacementError> for Error {
    fn from(error: ReplacementError) -> Self {
        Self::Replacement(error)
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
    use sqlx::{
        PgPool,
        error::ErrorKind::{ForeignKeyViolation, UniqueViolation},
    };

    use super::*;

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn a_transaction_the_database_undoes_to_break_a_deadlock_is_a_deadlock(pool: PgPool) {
        let mut first = pool.begin().await.unwrap();
        let mut second = pool.begin().await.unwrap();

        for (transaction, key) in [(&mut first, 1), (&mut second, 2)] {
            sqlx::query("SELECT pg_advisory_xact_lock($1)")
                .bind(key)
                .execute(&mut **transaction)
                .await
                .unwrap();
        }

        let (first_result, second_result) = tokio::join!(
            sqlx::query("SELECT pg_advisory_xact_lock(2)").execute(&mut *first),
            sqlx::query("SELECT pg_advisory_xact_lock(1)").execute(&mut *second),
        );

        let errors: Vec<Error> = [first_result, second_result]
            .into_iter()
            .filter_map(Result::err)
            .map(Error::from)
            .collect();

        assert!(matches!(errors.as_slice(), [Error::TransactionConflict]), "{errors:?}");
    }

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
            (
                UniqueViolation,
                &names[..],
                Error::UniqueViolation(UniqueViolationKind::Name),
            ),
            (
                UniqueViolation,
                &codes,
                Error::UniqueViolation(UniqueViolationKind::Code),
            ),
            (
                UniqueViolation,
                &["print_profiles_machine_model_nozzle_key"],
                Error::UniqueViolation(UniqueViolationKind::Profile),
            ),
            (
                UniqueViolation,
                &["product_variants_sku_key"],
                Error::UniqueViolation(UniqueViolationKind::Sku),
            ),
            (
                UniqueViolation,
                &["product_version_files_product_version_id_file_id_key"],
                Error::UniqueViolation(UniqueViolationKind::File),
            ),
            (
                UniqueViolation,
                &[
                    "recipe_lines_material_key",
                    "recipe_lines_printed_piece_version_filament_key",
                ],
                Error::UniqueViolation(UniqueViolationKind::RecipeElement),
            ),
            (
                UniqueViolation,
                &[
                    "bank_movements_receipt_id_key",
                    "bank_movements_purchase_id_key",
                    "bank_movements_declaration_id_key",
                    "bank_movements_payout_id_key",
                ],
                Error::InvalidValue("payment already matched".into()),
            ),
            (ForeignKeyViolation, &units, Error::UnitInUse),
            (
                ForeignKeyViolation,
                &["offers_supplier_id_fkey"],
                Error::ForeignKeyViolation,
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
                    Error::from_violation(&kind, constraint).map(|error| format!("{error:?}")),
                    Some(format!("{expected:?}")),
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

        assert!(matches!(
            Error::from(taken_name),
            Error::UniqueViolation(UniqueViolationKind::Name)
        ));
        assert!(matches!(Error::from(second_builtin), Error::Query(_)));
    }
}
