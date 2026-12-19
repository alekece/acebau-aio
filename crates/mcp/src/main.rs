//! MCP server of the Acebau back office: one tool per operation of the REST API, each calling the API.

mod config;
mod error_body;
mod server;

use std::io;

use clap::{Parser, Subcommand};
use tracing_subscriber::EnvFilter;

use crate::{
    config::{ApiClientConfig, HttpConfig},
    server::McpServer,
};

#[derive(Parser)]
#[command(version, about)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Serves MCP over Streamable HTTP at `/mcp` until asked to stop.
    Serve(HttpConfig),
    /// Serves MCP over the standard input and output until the input closes.
    Stdio(ApiClientConfig),
}

#[tokio::main]
async fn main() -> eyre::Result<()> {
    color_eyre::install()?;

    // Logs go to stderr, which the stdio transport leaves free.
    tracing_subscriber::fmt()
        .with_writer(io::stderr)
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")))
        .init();

    match Cli::parse().command {
        Command::Serve(config) => McpServer::new(&config.api)?.serve_http(&config).await?,
        Command::Stdio(config) => McpServer::new(&config)?.serve_stdio().await?,
    }

    Ok(())
}
