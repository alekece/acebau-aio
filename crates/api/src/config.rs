use std::{net::IpAddr, path::PathBuf};

use clap::Args;
use clap_config_fallback::ConfigArgs;

/// How the API listens and where it finds its database and the built web app.
///
/// Deliberately not `Debug`: the database URL may hold a password.
#[derive(Args, ConfigArgs, Clone)]
pub struct ApiConfig {
    /// Address to listen on. Keep the loopback default until authentication exists.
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
}
