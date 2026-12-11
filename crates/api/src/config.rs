use std::{net::IpAddr, path::PathBuf};

use acebau_database::{
    Apply, DatabaseOptions,
    models::{Settings, SettingsPatch},
    types::{CostFactor, LifetimeWarning},
};
use acebau_unit::DataSize;
use clap::Args;
use clap_config_fallback::ConfigArgs;
use deranged::RangedU32;

use crate::time::RangedDuration;

/// How the API listens, where it finds its database and files, and the settings it starts from.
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

    #[command(flatten)]
    pub files: FilesConfig,

    /// The overhead factor the shared settings start from, at least 1, such as `1.3`. Used only while no setting has
    /// been set; the settings change through the API.
    #[arg(long, env = "ACEBAU_OVERHEAD_FACTOR")]
    pub overhead_factor: Option<CostFactor>,

    /// The lifetime warning the shared settings start from, above 0 and at most 1, such as `0.8`. Used only while no
    /// setting has been set; the settings change through the API.
    #[arg(long, env = "ACEBAU_LIFETIME_WARNING")]
    pub lifetime_warning: Option<LifetimeWarning>,
}

impl ApiConfig {
    /// The settings the configuration sets, each other one at its default; none when it sets no setting.
    pub fn settings(&self) -> Option<Settings> {
        if self.overhead_factor.is_none() && self.lifetime_warning.is_none() {
            return None;
        }

        let patch = SettingsPatch {
            overhead_factor: self.overhead_factor,
            lifetime_warning: self.lifetime_warning,
            ..SettingsPatch::default()
        };

        Some(patch.apply(Settings::default()))
    }
}

/// Where the content of files is kept and the largest file received.
#[derive(Args, ConfigArgs, Clone)]
pub struct FilesConfig {
    /// The directory the content of files, such as the 3MF models of printed pieces, is kept in; created when
    /// missing.
    #[arg(long, env = "ACEBAU_STORAGE_DIR")]
    pub storage_dir: PathBuf,

    /// The largest file the API receives, 256 MiB by default.
    #[arg(long, env = "ACEBAU_MAX_FILE_SIZE", default_value = "256 MiB")]
    pub max_file_size: DataSize,
}

/// How the API uses its database connections; an unset value keeps the database's default.
#[derive(Args, ConfigArgs, Clone, Copy, Default)]
pub struct DatabaseConfig {
    /// The most database connections open at once.
    #[arg(long = "database-max-connections", env = "ACEBAU_DATABASE_MAX_CONNECTIONS")]
    pub max_connections: Option<RangedU32<1, 100>>,

    /// How long a request waits for a free database connection before failing, from 1 s to 1 h, such as `5s` or
    /// `1.5 s`.
    #[arg(long = "database-acquire-timeout", env = "ACEBAU_DATABASE_ACQUIRE_TIMEOUT")]
    pub acquire_timeout: Option<RangedDuration<1, 3600>>,
}

impl From<DatabaseConfig> for DatabaseOptions {
    fn from(config: DatabaseConfig) -> Self {
        let defaults = Self::default();

        Self {
            max_connections: config.max_connections.unwrap_or(defaults.max_connections),
            acquire_timeout: config
                .acquire_timeout
                .map(|timeout| *timeout)
                .unwrap_or(defaults.acquire_timeout),
        }
    }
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
