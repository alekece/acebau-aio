use std::{net::IpAddr, num::NonZeroUsize, str::FromStr};

use acebau_unit::DataSize;
use clap::{Args, Subcommand};
use eyre::WrapErr;

/// How MCP clients reach the server.
#[derive(Subcommand)]
pub enum Transport {
    /// Serves MCP over Streamable HTTP at `/mcp` until the process is asked to stop.
    Http(HttpConfig),
    /// Serves MCP over the standard input and output, one JSON-RPC message per line, until the input closes.
    Stdio,
}

/// How the MCP server listens over HTTP.
#[derive(Args)]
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

/// An MCP message limit of at least one whole byte, canonicalized to bytes.
#[derive(Clone, Copy, Debug)]
pub struct MessageSize(DataSize);

impl MessageSize {
    /// The validated limit in the format expected by the transports.
    pub fn bytes(self) -> eyre::Result<NonZeroUsize> {
        let bytes = usize::try_from(self.0.value())?;

        NonZeroUsize::try_from(bytes).wrap_err("the message size must be at least one whole byte")
    }
}

impl FromStr for MessageSize {
    type Err = eyre::Report;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        let size = value.parse::<DataSize>()?.canonicalize()?;
        let bytes = size.value();

        eyre::ensure!(
            bytes == bytes.trunc(),
            "the message size must be at least one whole byte"
        );

        let message_size = Self(size);
        message_size.bytes()?;

        Ok(message_size)
    }
}
