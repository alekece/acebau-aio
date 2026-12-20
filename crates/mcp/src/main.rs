//! MCP server of the Acebau back office: one tool per operation of the REST API, each calling the API.

mod config;
mod openapi;
mod server;

use std::{io, num::NonZeroUsize};

use acebau_unit::DataSize;
use clap::Parser;
use eyre::WrapErr;
use tracing_subscriber::EnvFilter;
use url::Url;

use crate::{config::Transport, server::McpServer};

#[derive(Parser)]
#[command(version, about)]
struct Cli {
    /// The address of the Acebau API the tools call, without its `/api` prefix.
    #[arg(long, global = true, env = "ACEBAU_API_URL", default_value = "http://127.0.0.1:8080")]
    api_url: Url,

    /// The largest incoming MCP message, including any base64 file content.
    #[arg(
        long,
        global = true,
        env = "ACEBAU_MCP_MAX_MESSAGE_SIZE",
        default_value = "343 MiB",
        value_parser = Self::parse_message_size
    )]
    max_message_size: NonZeroUsize,

    #[command(subcommand)]
    transport: Transport,
}

impl Cli {
    fn parse_message_size(value: &str) -> eyre::Result<NonZeroUsize> {
        let size: DataSize = value.parse()?;
        let bytes = usize::try_from(size.canonicalize()?.value().trunc())?;

        NonZeroUsize::try_from(bytes).wrap_err("the message size must be at least one byte")
    }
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
        .serve(cli.transport, cli.max_message_size.get())
        .await
}
