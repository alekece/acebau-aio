use std::{net::IpAddr, path::PathBuf};

use acebau_machines::{LifetimeWarning, MachineSettings, OverheadFactor};
use clap::Args;
use clap_config_fallback::ConfigArgs;

/// How the API listens, where it finds its database and the built web app, and the settings of its calculations.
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

    /// Directory of the built web app. Without it, only the API is served.
    #[arg(long, env = "ACEBAU_WEB_DIR")]
    pub web_dir: Option<PathBuf>,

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
}
