use std::time::Duration;

use deranged::RangedU32;
use sqlx::{PgPool, postgres::PgPoolOptions};
use url::Url;

use crate::{Error, MIGRATOR};

/// How the connection pool behaves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DatabaseOptions {
    /// The most connections open at once.
    pub max_connections: RangedU32<1, 100>,
    /// How long an operation waits for a free connection before failing.
    pub acquire_timeout: Duration,
}

/// At most 10 connections, waited for 5 seconds so an unreachable database is reported quickly.
impl Default for DatabaseOptions {
    fn default() -> Self {
        Self {
            max_connections: RangedU32::new_static::<10>(),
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
        let pool = PgPoolOptions::new()
            .max_connections(options.max_connections.get())
            .acquire_timeout(options.acquire_timeout)
            .connect(url.as_str())
            .await
            .map_err(Error::Connect)?;

        MIGRATOR.run(&pool).await.map_err(Error::Migrate)?;

        Ok(Self { pool })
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
