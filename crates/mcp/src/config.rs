use std::net::IpAddr;

use clap::{Args, Subcommand};

/// How MCP clients reach the server.
#[derive(Subcommand, Clone)]
pub enum Transport {
    /// Serves MCP over Streamable HTTP at `/mcp` until the process is asked to stop.
    Http(HttpConfig),
    /// Serves MCP over the standard input and output, one JSON-RPC message per line, until the input closes.
    Stdio,
}

/// How the MCP server listens over HTTP.
#[derive(Args, Clone)]
pub struct HttpConfig {
    /// Address to listen on.
    // Loopback by default: the server has no authentication yet.
    #[arg(long, env = "ACEBAU_MCP_HOST", default_value = "127.0.0.1")]
    pub host: IpAddr,

    /// Port to listen on.
    #[arg(long, env = "ACEBAU_MCP_PORT", default_value_t = 8090)]
    pub port: u16,

    /// The host names a request may address the server by, each optionally with a port, separated by commas; a
    /// request for any other host is refused.
    #[arg(
        long,
        env = "ACEBAU_MCP_ALLOWED_HOSTS",
        value_delimiter = ',',
        default_value = "localhost,127.0.0.1,::1"
    )]
    pub allowed_hosts: Vec<String>,
}
