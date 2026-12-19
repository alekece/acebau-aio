use std::net::IpAddr;

use clap::Args;
use url::Url;

/// The Acebau API the tools call.
#[derive(Args, Clone)]
pub struct ApiClientConfig {
    /// The address of the Acebau API, without its `/api` prefix.
    #[arg(long, env = "ACEBAU_API_URL", default_value = "http://127.0.0.1:8080")]
    pub api_url: Url,
}

/// How the MCP server listens over HTTP, and the API its tools call.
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

    #[command(flatten)]
    pub api: ApiClientConfig,
}
