use thiserror::Error;

use crate::types::ValueError;

/// A database operation that failed.
#[derive(Debug, Error)]
pub enum DatabaseError {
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
    /// The complete entity breaks a domain rule.
    #[error("the entity is invalid")]
    Invalid(#[source] ValueError),
    /// The query failed, or a stored record breaks a rule of its domain type.
    #[error("database query failed")]
    Query(#[source] sqlx::Error),
}

/// A failed query, telling a name already taken apart: names are the only unique columns besides identifiers.
impl From<sqlx::Error> for DatabaseError {
    fn from(error: sqlx::Error) -> Self {
        match error.as_database_error() {
            Some(database_error) if database_error.is_unique_violation() => Self::NameTaken,
            _ => Self::Query(error),
        }
    }
}
