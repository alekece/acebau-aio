use std::{net::IpAddr, num::NonZeroU16, path::PathBuf};

use acebau_database::{
    Apply, DatabaseOptions,
    models::{Settings, SettingsPatch},
    types::{NonNegative, Percentage, Positive},
};
use acebau_unit::{DataSize, Scalar};
use clap::{Args, builder::TypedValueParser};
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

    /// The most accounting books prepared at once.
    #[arg(long, env = "ACEBAU_MAX_BOOK_EXPORTS", default_value = "4")]
    pub max_book_exports: NonZeroU16,

    /// The most archives of supporting documents prepared at once.
    #[arg(long, env = "ACEBAU_MAX_EVIDENCE_EXPORTS", default_value = "4")]
    pub max_evidence_exports: NonZeroU16,

    /// The overhead rate the shared settings start from, at least 0, such as `0.3` for 30 % more. Used only while no
    /// setting has been set; the settings change through the API.
    #[arg(long, env = "ACEBAU_OVERHEAD_RATE", value_parser = str::parse::<Scalar>.try_map(NonNegative::new))]
    pub overhead_rate: Option<NonNegative<Scalar>>,

    /// The lifetime warning the shared settings start from, above 0 and at most 1, such as `0.8`. Used only while no
    /// setting has been set; the settings change through the API.
    #[arg(
        long,
        env = "ACEBAU_LIFETIME_WARNING",
        value_parser = str::parse::<Scalar>.try_map(Percentage::new).try_map(Positive::new)
    )]
    pub lifetime_warning: Option<Positive<Percentage>>,
}

impl ApiConfig {
    /// The settings the configuration sets, each other one at its default; none when it sets no setting.
    pub fn settings(&self) -> Option<Settings> {
        if self.overhead_rate.is_none() && self.lifetime_warning.is_none() {
            return None;
        }

        let patch = SettingsPatch {
            overhead_rate: self.overhead_rate,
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
    #[arg(
        long,
        env = "ACEBAU_MAX_FILE_SIZE",
        default_value = "256 MiB",
        value_parser = str::parse::<DataSize>.try_map(NonNegative::new)
    )]
    pub max_file_size: NonNegative<DataSize>,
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

    #[derive(Parser)]
    struct TestApiConfig {
        #[command(flatten)]
        api: ApiConfig,
    }

    impl TestApiConfig {
        /// The configuration of the API with `settings` among its arguments.
        fn parse(settings: &[&str]) -> Result<ApiConfig, clap::Error> {
            let required = [
                "test",
                "--database-url",
                "postgres://localhost/acebau",
                "--storage-dir",
                "storage",
            ];

            Self::try_parse_from(required.iter().chain(settings)).map(|config| config.api)
        }
    }

    #[test]
    fn settings_start_from_the_configured_values_within_their_bounds() {
        let config = TestApiConfig::parse(&["--overhead-rate", "0.5", "--lifetime-warning", "1"]).unwrap();

        let settings = config.settings().unwrap();

        assert_eq!(settings.overhead_rate.to_string(), "0.5");
        assert_eq!(settings.lifetime_warning.to_string(), "1");
        assert_eq!(settings.loss_rate, Settings::default().loss_rate);
        assert!(TestApiConfig::parse(&[]).unwrap().settings().is_none());

        for invalid in [
            ["--overhead-rate", "-0.1"],
            ["--overhead-rate", "high"],
            ["--lifetime-warning", "0"],
            ["--lifetime-warning", "1.01"],
        ] {
            assert!(TestApiConfig::parse(&invalid).is_err(), "{invalid:?}");
        }
    }

    #[test]
    fn export_limits_are_positive_and_independent() {
        let defaults = TestApiConfig::parse(&[]).unwrap();
        let config = TestApiConfig::parse(&["--max-book-exports", "1", "--max-evidence-exports", "3"]).unwrap();

        assert_eq!(defaults.max_book_exports.get(), 4);
        assert_eq!(defaults.max_evidence_exports.get(), 4);
        assert_eq!(config.max_book_exports.get(), 1);
        assert_eq!(config.max_evidence_exports.get(), 3);
        assert!(TestApiConfig::parse(&["--max-book-exports", "0"]).is_err());
        assert!(TestApiConfig::parse(&["--max-evidence-exports", "0"]).is_err());
    }

    #[test]
    fn the_file_size_limit_cannot_be_negative() {
        let config = TestApiConfig::parse(&["--max-file-size", "0 B"]).unwrap();

        assert_eq!(*config.files.max_file_size, DataSize::default());
        assert!(TestApiConfig::parse(&["--max-file-size=-1 B"]).is_err());
    }

    #[test]
    fn database_options_reject_values_that_cannot_build_a_pool() {
        assert!(TestConfig::try_parse_from(["test", "--database-max-connections", "0"]).is_err());
        assert!(TestConfig::try_parse_from(["test", "--database-max-connections", "101"]).is_err());
        assert!(TestConfig::try_parse_from(["test", "--database-acquire-timeout", "9223372036854775807s",]).is_err());
    }
}
