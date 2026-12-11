use std::{net::IpAddr, path::PathBuf};

use acebau_database::{
    DatabaseOptions,
    models::{LifetimeWarning, OverheadFactor},
};
use acebau_unit::DataSize;
use clap::Args;
use clap_config_fallback::ConfigArgs;
use deranged::RangedU32;

use crate::{multipart::MultipartOptions, time::RangedDuration};

/// How the API listens, where it finds its database and files, and the settings of its calculations.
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

    /// The directory the content of files, such as the 3MF models of printed pieces, is kept in; created when
    /// missing.
    #[arg(long, env = "ACEBAU_STORAGE_DIRECTORY")]
    pub storage_directory: PathBuf,

    /// The largest file the API receives: 256 MiB by default. Written in bytes, with the `B` symbol in a flag or an
    /// environment variable, such as `268435456 B`.
    #[arg(long, env = "ACEBAU_MAX_FILE_SIZE", default_value = "268435456 B")]
    pub max_file_size: DataSize,

    /// What multiplies a machine's electricity and amortization for unexpected expenses, at least 1.
    #[arg(long, env = "ACEBAU_OVERHEAD_FACTOR", default_value_t)]
    pub overhead_factor: OverheadFactor,

    /// The share of its model's lifetime from which a machine shows as ageing, above 0 and at most 1.
    #[arg(long, env = "ACEBAU_LIFETIME_WARNING", default_value_t)]
    pub lifetime_warning: LifetimeWarning,
}

impl ApiConfig {
    /// The settings every machine's figures are calculated with.
    pub fn machine_settings(&self) -> MachineSettings {
        MachineSettings {
            overhead_factor: self.overhead_factor,
            lifetime_warning: self.lifetime_warning,
        }
    }

    /// How files are received.
    pub(crate) fn multipart_options(&self) -> MultipartOptions {
        MultipartOptions {
            limit: self.max_file_size,
        }
    }
}

/// The settings every machine's figures are calculated with.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct MachineSettings {
    pub overhead_factor: OverheadFactor,
    pub lifetime_warning: LifetimeWarning,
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
