use std::time::Duration;

use sqlx::{PgPool, postgres::PgPoolOptions};
use url::Url;

use crate::{DatabaseError, MIGRATOR};

/// How long an operation waits for a free connection before failing, so an unreachable database is reported
/// quickly.
const ACQUIRE_TIMEOUT: Duration = Duration::from_secs(5);

/// Shared handle to the database. Cloning it is cheap and reuses the same connections.
// Not `Debug`: the connection options hold the password.
#[derive(Clone)]
pub struct Database {
    pub(crate) pool: PgPool,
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
        sqlx::query("SELECT 1").execute(&self.pool).await?;

        Ok(())
    }
}

impl From<PgPool> for Database {
    fn from(pool: PgPool) -> Self {
        Self { pool }
    }
}
