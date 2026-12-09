use std::{
    num::NonZeroU32,
    time::{Duration, Instant},
};

use sqlx::{PgPool, postgres::PgPoolOptions};
use url::Url;

use crate::{Error, MIGRATOR};

/// How the connection pool behaves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DatabaseOptions {
    /// The most connections open at once.
    pub max_connections: NonZeroU32,
    /// How long an operation waits for a free connection before failing.
    pub acquire_timeout: Duration,
}

/// At most 10 connections, waited for 5 seconds so an unreachable database is reported quickly.
impl Default for DatabaseOptions {
    fn default() -> Self {
        Self {
            max_connections: NonZeroU32::MIN.saturating_add(9),
            acquire_timeout: Duration::from_secs(5),
        }
    }
}

/// Shared handle to the database. Cloning it is cheap and reuses the same connections.
// Not `Debug`: the connection options hold the password.
#[derive(Clone)]
pub struct Database {
    pub(crate) pool: PgPool,
}

impl Database {
    /// Connects to the database at `url` with the default options and applies the migrations it lacks.
    pub async fn connect(url: &Url) -> Result<Self, Error> {
        Self::connect_with(url, DatabaseOptions::default()).await
    }

    /// Connects to the database at `url` with `options` and applies the migrations it lacks.
    pub async fn connect_with(url: &Url, options: DatabaseOptions) -> Result<Self, Error> {
        Self::validate_options(options)?;

        let pool = PgPoolOptions::new()
            .max_connections(options.max_connections.get())
            .acquire_timeout(options.acquire_timeout)
            .connect(url.as_str())
            .await
            .map_err(Error::Connect)?;

        MIGRATOR.run(&pool).await.map_err(Error::Migrate)?;

        Ok(Self { pool })
    }

    fn validate_options(options: DatabaseOptions) -> Result<(), Error> {
        Instant::now()
            .checked_add(options.acquire_timeout)
            .map(|_| ())
            .ok_or(Error::InvalidOptions)
    }

    /// Checks that the database is reachable.
    pub async fn ping(&self) -> Result<(), Error> {
        sqlx::query("SELECT 1").execute(&self.pool).await?;

        Ok(())
    }
}

impl From<PgPool> for Database {
    fn from(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invalid_acquire_timeouts_are_rejected_before_connecting() {
        let options = DatabaseOptions {
            acquire_timeout: Duration::MAX,
            ..DatabaseOptions::default()
        };
        assert!(matches!(
            Database::validate_options(options),
            Err(Error::InvalidOptions)
        ));
    }
}
