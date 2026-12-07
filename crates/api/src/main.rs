use std::path::PathBuf;

use acebau_api::{Api, ApiConfig};
use clap::{Parser, Subcommand};
use clap_config_fallback::{ConfigParser, ConfigSubcommand};
use tracing_subscriber::EnvFilter;

#[derive(Parser, ConfigParser)]
#[command(version, about)]
struct Cli {
    /// Optional TOML config file. Precedence: flag, then environment variable, then file, then default.
    #[arg(long, env = "ACEBAU_CONFIG")]
    #[config(path)]
    config: Option<PathBuf>,

    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand, ConfigSubcommand)]
enum Command {
    /// Serves the API until asked to stop.
    Serve(ApiConfig),
    /// Prints the API's OpenAPI document.
    Openapi,
}

#[tokio::main]
async fn main() -> eyre::Result<()> {
    color_eyre::install()?;

    match Cli::parse_with_config().command {
        Command::Serve(config) => {
            tracing_subscriber::fmt()
                .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")))
                .init();

            // `Display` describes one layer only; eyre prints the `source()` chain once, here.
            Api::init(config).await?.run().await?;
        }
        Command::Openapi => println!("{}", Api::openapi().to_pretty_json()?),
    }

    Ok(())
}
