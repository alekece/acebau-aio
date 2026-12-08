//! Access to the PostgreSQL database that stores every business record.

mod environments;
mod machines;
mod models;
mod record;
mod repository;

use std::time::Duration;

use sqlx::{PgPool, migrate::Migrator, postgres::PgPoolOptions};
use thiserror::Error;
use url::Url;

pub use crate::{
    machines::{ConfirmedMachines, MachineFilter, MachineOwner},
    record::Record,
    repository::Repository,
};

/// How long an operation waits for a free connection before failing, so an unreachable database is reported
/// quickly.
const ACQUIRE_TIMEOUT: Duration = Duration::from_secs(5);

/// The migrations that bring a database to the current schema. They only add to it.
pub static MIGRATOR: Migrator = sqlx::migrate!();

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
    /// Another record of the same kind already has this name; for a model, this brand and name.
    #[error("the name is already taken")]
    NameTaken,
    /// The record refers to another, such as a machine to its model, that does not exist.
    #[error("the record refers to one that does not exist")]
    UnknownReference,
    /// The machines of a record being deleted differ from those its deletion was confirmed with.
    #[error("the machines attached to the record changed")]
    AttachmentsChanged,
    /// The query failed, or a stored record breaks a rule of its domain type.
    #[error("database query failed")]
    Query(#[source] sqlx::Error),
}

impl DatabaseError {
    /// Reads the error of a query writing a record, telling a name already taken and an unknown reference apart.
    fn from_write(error: sqlx::Error) -> Self {
        match error.as_database_error() {
            Some(database_error) if database_error.is_unique_violation() => Self::NameTaken,
            Some(database_error) if database_error.is_foreign_key_violation() => Self::UnknownReference,
            _ => Self::Query(error),
        }
    }
}

/// Shared handle to the database. Cloning it is cheap and reuses the same connections.
// Not `Debug`: the connection options hold the password.
#[derive(Clone)]
pub struct Database {
    pool: PgPool,
}

impl Database {
    /// Connects to the database at `url` and applies the migrations it lacks.
    pub async fn connect(url: &Url) -> Result<Self, DatabaseError> {
        let pool = PgPoolOptions::new()
            .acquire_timeout(ACQUIRE_TIMEOUT)
            .connect(url.as_str())
            .await
            .map_err(DatabaseError::Connect)?;

        MIGRATOR.run(&pool).await.map_err(DatabaseError::Migrate)?;

        Ok(Self { pool })
    }

    /// Checks that the database is reachable.
    pub async fn ping(&self) -> Result<(), DatabaseError> {
        sqlx::query("SELECT 1")
            .execute(&self.pool)
            .await
            .map_err(DatabaseError::Query)?;

        Ok(())
    }
}

impl From<PgPool> for Database {
    fn from(pool: PgPool) -> Self {
        Self { pool }
    }
}
