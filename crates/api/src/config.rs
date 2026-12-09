use std::{net::IpAddr, path::PathBuf, time::Duration};

use acebau_database::DatabaseOptions;
use clap::Args;
use clap_config_fallback::ConfigArgs;

/// How the API listens and where it finds its database and the built web app.
// Not `Debug`: the database URL may hold a password.
#[derive(Args, ConfigArgs, Clone)]
pub struct ApiConfig {
    /// Address to listen on.
    // Loopback by default: the API has no authentication yet.
    #[arg(long, env = "ACEBAU_HOST", default_value = "127.0.0.1")]
    pub host: IpAddr,

    /// Port to listen on.
    #[arg(long, env = "ACEBAU_PORT", default_value_t = 8080)]
    pub port: u16,

    /// PostgreSQL connection URL.
    // Parsed at startup rather than by clap, whose errors would print it with its password.
    #[arg(long, env = "ACEBAU_DATABASE_URL", hide_env_values = true)]
    pub database_url: String,

    #[command(flatten)]
    #[config(no_flatten)]
    pub database: DatabaseConfig,

    /// Directory of the built web app. Without it, only the API is served.
    #[arg(long, env = "ACEBAU_WEB_DIR")]
    pub web_dir: Option<PathBuf>,
}

/// How the API uses its database connections; an unset value keeps the database's default.
#[derive(Args, ConfigArgs, Clone, Copy, Default)]
pub struct DatabaseConfig {
    /// The most database connections open at once.
    #[arg(long = "database-max-connections", env = "ACEBAU_DATABASE_MAX_CONNECTIONS")]
    pub max_connections: Option<u32>,

    /// How long a request waits for a free database connection before failing, such as `5s`.
    #[arg(
        long = "database-acquire-timeout",
        env = "ACEBAU_DATABASE_ACQUIRE_TIMEOUT",
        value_parser = humantime::parse_duration
    )]
    #[config(value_format = humantime::format_duration)]
    pub acquire_timeout: Option<Duration>,
}

impl From<DatabaseConfig> for DatabaseOptions {
    fn from(config: DatabaseConfig) -> Self {
        let defaults = Self::default();

        Self {
            max_connections: config.max_connections.unwrap_or(defaults.max_connections),
            acquire_timeout: config.acquire_timeout.unwrap_or(defaults.acquire_timeout),
        }
    }
}
