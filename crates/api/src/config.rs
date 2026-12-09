use std::{net::IpAddr, path::PathBuf, time::Duration};

use acebau_database::DatabaseOptions;
use clap::Args;
use clap_config_fallback::ConfigArgs;
use jiff::SignedDuration;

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

    /// How long a request waits for a free database connection before failing, such as `5s` or `1m 30s`.
    #[arg(
        long = "database-acquire-timeout",
        env = "ACEBAU_DATABASE_ACQUIRE_TIMEOUT",
        value_parser = parse_duration
    )]
    #[config(value_format = format_duration)]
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

/// Parses a non-negative duration written in a friendly format, such as `5s`, or in ISO 8601, such as `PT5S`.
fn parse_duration(text: &str) -> Result<Duration, String> {
    let duration: SignedDuration = text.parse().map_err(|error: jiff::Error| error.to_string())?;

    Duration::try_from(duration).map_err(|_| "the duration is negative".to_owned())
}

/// Writes `duration` in the friendly format [`parse_duration`] reads.
fn format_duration(duration: Duration) -> String {
    SignedDuration::try_from(duration).map_or_else(|error| error.to_string(), |duration| format!("{duration:#}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn durations_read_friendly_and_iso_formats_and_reject_negative_ones() {
        assert_eq!(parse_duration("5s"), Ok(Duration::from_secs(5)));
        assert_eq!(parse_duration("1m 30s"), Ok(Duration::from_secs(90)));
        assert_eq!(parse_duration("PT5S"), Ok(Duration::from_secs(5)));
        assert!(parse_duration("-5s").is_err());
        assert!(parse_duration("soon").is_err());
        assert_eq!(
            parse_duration(&format_duration(Duration::from_millis(1500))),
            Ok(Duration::from_millis(1500))
        );
    }
}
