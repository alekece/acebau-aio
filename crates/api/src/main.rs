use std::path::PathBuf;

use acebau_api::{Api, ApiConfig};
use clap::Parser;
use clap_config_fallback::ConfigParser;
use tracing_subscriber::EnvFilter;

#[derive(Parser, ConfigParser)]
#[command(name = "acebau-api", about = "REST API of the Acebau back office")]
struct Cli {
    /// Optional TOML config file. Precedence: flag, then environment variable, then file, then default.
    #[arg(long, env = "ACEBAU_CONFIG")]
    #[config(path)]
    config: Option<PathBuf>,

    #[command(flatten)]
    api: ApiConfig,
}

#[tokio::main]
async fn main() -> eyre::Result<()> {
    color_eyre::install()?;

    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")))
        .init();

    let cli = Cli::parse_with_config();

    // `Display` describes one layer only; eyre prints the `source()` chain once, here.
    Api::init(cli.api).await?.run().await?;

    Ok(())
}
