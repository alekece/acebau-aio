//! Access to the PostgreSQL database that stores every business record.

use std::time::Duration;

use sqlx::{PgPool, postgres::PgPoolOptions};
use thiserror::Error;
use url::Url;

/// How long an operation waits for a free connection before failing, so an unreachable database is reported
/// quickly.
const ACQUIRE_TIMEOUT: Duration = Duration::from_secs(5);

/// A database operation that failed.
#[derive(Debug, Error)]
pub enum DatabaseError {
    #[error("cannot connect to the database")]
    Connect(#[source] sqlx::Error),
    #[error("database query failed")]
    Query(#[source] sqlx::Error),
}

/// Shared handle to the database. Cloning it is cheap and reuses the same connections.
// Not `Debug`: the connection options hold the password.
#[derive(Clone)]
pub struct Database {
    pool: PgPool,
}

impl Database {
    /// Opens a connection pool to the database at `url`.
    pub async fn connect(url: &Url) -> Result<Self, DatabaseError> {
        let pool = PgPoolOptions::new()
            .acquire_timeout(ACQUIRE_TIMEOUT)
            .connect(url.as_str())
            .await
            .map_err(DatabaseError::Connect)?;

        Ok(Self { pool })
    }

    /// Checks that the database answers a query.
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
