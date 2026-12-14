use std::{io, path::PathBuf};

use acebau_api::{Api, ApiConfig, Routes};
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
#[expect(clippy::large_enum_variant, reason = "parsed once, at startup")]
enum Command {
    /// Serves the API until asked to stop.
    Serve(ApiConfig),
    /// Prints the API's OpenAPI document.
    Openapi,
}

#[tokio::main]
async fn main() -> eyre::Result<()> {
    color_eyre::install()?;

    // Logs go to stderr so they never mix with a command's output.
    tracing_subscriber::fmt()
        .with_writer(io::stderr)
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")))
        .init();

    match Cli::parse_with_config().command {
        // `Display` describes one layer only; eyre prints the `source()` chain once, here.
        Command::Serve(config) => Api::init(config).await?.run().await?,
        Command::Openapi => println!("{}", Routes::default().openapi().to_pretty_json()?),
    }

    Ok(())
}
