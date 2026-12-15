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
    /// A write would duplicate a value that `constraint` keeps unique, such as a name.
    #[error("the unique constraint {constraint} is violated")]
    UniqueViolation { constraint: String },
    /// A write would refer to a record that does not exist, through the foreign key `constraint`.
    #[error("the foreign key constraint {constraint} is violated")]
    ForeignKeyViolation { constraint: String },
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

/// A failed query, telling unique and foreign key violations apart.
impl From<sqlx::Error> for Error {
    fn from(error: sqlx::Error) -> Self {
        match error.as_database_error() {
            Some(database_error) if database_error.is_unique_violation() => Self::UniqueViolation {
                constraint: database_error.constraint().unwrap_or_default().to_owned(),
            },
            Some(database_error) if database_error.is_foreign_key_violation() => Self::ForeignKeyViolation {
                constraint: database_error.constraint().unwrap_or_default().to_owned(),
            },
            _ => Self::Query(error),
        }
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
