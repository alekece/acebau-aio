use thiserror::Error as ThisError;

use crate::{
    models::EnvironmentError,
    types::{NonBlankError, NonNegativeError, PercentageError},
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
    /// Another record of the same kind already has this name.
    #[error("the name is already taken")]
    NameTaken,
    /// A value or an entity breaks one of its rules.
    #[error(transparent)]
    Invalid(Box<dyn std::error::Error + Send + Sync>),
    /// The query failed, or a stored record breaks a rule of its domain type.
    #[error("database query failed")]
    Query(#[source] sqlx::Error),
}

/// A failed query, telling a name already taken apart: names are the only unique columns besides identifiers.
impl From<sqlx::Error> for Error {
    fn from(error: sqlx::Error) -> Self {
        match error.as_database_error() {
            Some(database_error) if database_error.is_unique_violation() => Self::NameTaken,
            _ => Self::Query(error),
        }
    }
}

impl From<NonBlankError> for Error {
    fn from(error: NonBlankError) -> Self {
        Self::Invalid(Box::new(error))
    }
}

impl From<NonNegativeError> for Error {
    fn from(error: NonNegativeError) -> Self {
        Self::Invalid(Box::new(error))
    }
}

impl From<PercentageError> for Error {
    fn from(error: PercentageError) -> Self {
        Self::Invalid(Box::new(error))
    }
}

impl From<EnvironmentError> for Error {
    fn from(error: EnvironmentError) -> Self {
        Self::Invalid(Box::new(error))
    }
}
