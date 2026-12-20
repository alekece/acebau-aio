//! MCP server of the Acebau back office: one tool per operation of the REST API, each calling the API.

mod config;
mod openapi;
mod server;

use std::io;

use clap::Parser;
use eyre::Result;
use tracing::Level;
use tracing_subscriber::{EnvFilter, Layer, filter::filter_fn, layer::SubscriberExt, util::SubscriberInitExt};
use url::Url;

use crate::{
    config::{MessageSize, Transport},
    server::McpServer,
};

#[derive(Parser)]
#[command(version, about)]
struct Cli {
    /// The address of the Acebau API the tools call, without its `/api` prefix.
    #[arg(long, global = true, env = "ACEBAU_API_URL", default_value = "http://127.0.0.1:8080")]
    api_url: Url,

    /// The largest incoming MCP message, including any base64 file content.
    #[arg(long, global = true, env = "ACEBAU_MCP_MAX_MESSAGE_SIZE", default_value = "343 MiB")]
    max_message_size: MessageSize,

    #[command(subcommand)]
    transport: Transport,
}

#[tokio::main]
async fn main() -> Result<()> {
    color_eyre::install()?;

    // Logs go to stderr, which the stdio transport leaves free.
    let logs = tracing_subscriber::fmt::layer()
        .with_writer(io::stderr)
        .with_filter(filter_fn(|metadata| {
            // Verbose protocol and HTTP client logs can contain complete tool arguments or answers.
            let target = metadata.target();
            let logs_mcp_payloads = target.starts_with("rmcp::") || target.starts_with("rmcp_openapi::");

            !logs_mcp_payloads || *metadata.level() <= Level::INFO
        }))
        .with_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")));

    tracing_subscriber::registry().with(logs).init();

    let cli = Cli::parse();

    McpServer::new(cli.api_url)?
        .serve(cli.transport, cli.max_message_size.bytes()?)
        .await?;

    Ok(())
}
