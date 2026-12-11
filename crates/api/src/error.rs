use std::{io, net::SocketAddr, path::PathBuf};

use acebau_database::Error as DatabaseError;
use thiserror::Error as ThisError;

/// The API failed to start or stopped on an error.
#[derive(Debug, ThisError)]
pub enum Error {
    /// The message never shows the URL, which may hold a password.
    #[error("invalid database URL")]
    DatabaseUrl(#[source] url::ParseError),
    #[error("database error")]
    Database(#[from] DatabaseError),
    #[error("cannot open the files directory {}", path.display())]
    FilesDirectory {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("cannot listen on {address}")]
    Bind {
        address: SocketAddr,
        #[source]
        source: io::Error,
    },
    #[error("cannot install the stop signal handler")]
    Signal(#[source] io::Error),
    #[error("server stopped on an error")]
    Serve(#[source] io::Error),
}
