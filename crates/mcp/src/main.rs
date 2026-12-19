//! MCP server of the Acebau back office: one tool per operation of the REST API, each calling the API.

mod config;
mod openapi;
mod server;

use std::{io, net::SocketAddr};

use clap::{Parser, Subcommand};
use tokio::{
    io::{join, stdin, stdout},
    net::TcpListener,
    signal::{
        self,
        unix::{SignalKind, signal},
    },
};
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
        Command::Serve(config) => {
            let listener = TcpListener::bind(SocketAddr::new(config.host, config.port)).await?;
            let mut terminate = signal(SignalKind::terminate())?;

            let shutdown = async move {
                tokio::select! {
                    _ = signal::ctrl_c() => {}
                    _ = terminate.recv() => {}
                }
            };

            McpServer::new(&config.api)?
                .serve_http(listener, &config.allowed_hosts, shutdown)
                .await?;
        }
        Command::Stdio(config) => McpServer::new(&config)?.serve_io(join(stdin(), stdout())).await?,
    }

    Ok(())
}
