use std::{net::IpAddr, num::NonZeroU32, path::PathBuf};

use acebau_database::DatabaseOptions;
use clap::Args;
use clap_config_fallback::ConfigArgs;
use deranged::RangedU32;

use crate::time::RangedHumanDuration;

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
    pub max_connections: Option<RangedU32<1, 100>>,

    /// How long a request waits for a free database connection before failing, such as `5s` or `1m 30s`.
    #[arg(
        long = "database-acquire-timeout",
        env = "ACEBAU_DATABASE_ACQUIRE_TIMEOUT",
        value_parser = clap::value_parser!(RangedHumanDuration<1, 3600>)
    )]
    #[config(value_format = format_duration)]
    pub acquire_timeout: Option<RangedHumanDuration<1, 3600>>,
}

impl From<DatabaseConfig> for DatabaseOptions {
    fn from(config: DatabaseConfig) -> Self {
        let defaults = Self::default();

        Self {
            max_connections: config
                .max_connections
                .and_then(|value| NonZeroU32::new(value.get()))
                .unwrap_or(defaults.max_connections),
            acquire_timeout: config
                .acquire_timeout
                .map(|timeout| **timeout)
                .unwrap_or(defaults.acquire_timeout),
        }
    }
}

/// Writes `duration` in the friendly format `RangedHumanDuration` reads.
fn format_duration(duration: RangedHumanDuration<1, 3600>) -> String {
    jiff::SignedDuration::try_from(**duration)
        .map_or_else(|error| error.to_string(), |duration| format!("{duration:#}"))
}

#[cfg(test)]
mod tests {
    use clap::Parser;

    use super::*;

    #[derive(Parser)]
    struct TestConfig {
        #[command(flatten)]
        database: DatabaseConfig,
    }

    #[test]
    fn database_options_reject_values_that_cannot_build_a_pool() {
        assert!(TestConfig::try_parse_from(["test", "--database-max-connections", "0"]).is_err());
        assert!(TestConfig::try_parse_from(["test", "--database-max-connections", "101"]).is_err());
        assert!(TestConfig::try_parse_from(["test", "--database-acquire-timeout", "9223372036854775807s",]).is_err());
    }
}
