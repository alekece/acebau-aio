//! Access to the PostgreSQL database that stores every business record.

use sqlx::{PgPool, postgres::PgPoolOptions};
use thiserror::Error;
use url::Url;

/// A database operation that failed.
#[derive(Debug, Error)]
pub enum DatabaseError {
    #[error("cannot connect to the database")]
    Connect(#[source] sqlx::Error),
    #[error("database query failed")]
    Query(#[source] sqlx::Error),
}

/// Shared handle to the database. Cloning it is cheap and reuses the same connection pool.
///
/// Deliberately not `Debug`: the pool options hold the connection password.
#[derive(Clone)]
pub struct Database {
    pool: PgPool,
}

impl Database {
    /// Opens a connection pool to the database at `url`.
    pub async fn connect(url: &Url) -> Result<Self, DatabaseError> {
        let pool = PgPoolOptions::new()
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
