use std::{net::IpAddr, num::NonZeroUsize, str::FromStr};

use acebau_unit::{DataSize, Decimal, ParseError};
use clap::{Args, Subcommand};
use thiserror::Error;

/// Why an MCP message size cannot be used as a transport limit.
#[derive(Debug, Error)]
pub enum MessageSizeError {
    #[error(transparent)]
    Quantity(#[from] ParseError),
    #[error("the message size must be at least one whole byte")]
    NotPositiveWholeBytes,
    #[error("the message size is too large for this platform")]
    TooLarge,
}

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
    pub fn bytes(self) -> Result<NonZeroUsize, MessageSizeError> {
        let bytes = usize::try_from(self.0.value()).map_err(|_| MessageSizeError::TooLarge)?;

        NonZeroUsize::new(bytes).ok_or(MessageSizeError::NotPositiveWholeBytes)
    }
}

impl FromStr for MessageSize {
    type Err = MessageSizeError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        let size = value
            .parse::<DataSize>()?
            .canonicalize()
            .map_err(|_| ParseError::Inexact)?;

        let bytes = size.value();

        if bytes < Decimal::ONE || bytes != bytes.trunc() {
            return Err(MessageSizeError::NotPositiveWholeBytes);
        }

        let message_size = Self(size);
        message_size.bytes()?;

        Ok(message_size)
    }
}
