use std::{io, path::PathBuf};

use thiserror::Error as ThisError;

use crate::StorageKey;

/// A storage operation that failed.
#[derive(Debug, ThisError)]
pub enum StorageError {
    /// The storage's directory cannot be created or opened.
    #[error("cannot open the storage directory {}", path.display())]
    Open {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    /// No content is kept under the key.
    #[error("no content is kept under the key {0}")]
    NotFound(StorageKey),
    /// A key the storage never gives.
    #[error("invalid storage key")]
    InvalidKey,
    /// Content cannot be written, read or deleted.
    #[error("cannot access the stored content")]
    Io(#[from] io::Error),
}
