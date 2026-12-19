//! MCP server of the Acebau back office: one tool per operation of the REST API, each calling the API.

mod config;
mod openapi;
mod server;

use std::io;

use acebau_api::FilesConfig;
use acebau_unit::DataSize;
use clap::Parser;
use tracing_subscriber::EnvFilter;
use url::Url;

use crate::{config::Transport, server::McpServer};

#[derive(Parser)]
#[command(version, about)]
struct Cli {
    /// The address of the Acebau API the tools call, without its `/api` prefix.
    #[arg(long, global = true, env = "ACEBAU_API_URL", default_value = "http://127.0.0.1:8080")]
    api_url: Url,

    /// The API's file size limit, used to size incoming MCP messages.
    #[arg(long, global = true, env = "ACEBAU_MAX_FILE_SIZE", default_value = FilesConfig::DEFAULT_MAX_FILE_SIZE)]
    max_file_size: DataSize,

    #[command(subcommand)]
    transport: Transport,
}

#[tokio::main]
async fn main() -> eyre::Result<()> {
    color_eyre::install()?;

    // Logs go to stderr, which the stdio transport leaves free.
    tracing_subscriber::fmt()
        .with_writer(io::stderr)
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")))
        .init();

    let cli = Cli::parse();

    McpServer::new(cli.api_url)?
        .serve(cli.transport, FilesConfig::max_json_upload_bytes(cli.max_file_size))
        .await
}
