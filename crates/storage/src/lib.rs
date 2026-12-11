//! The content of files, such as the 3MF models of printed pieces, kept whole under opaque keys in a directory.

mod error;
mod key;
mod storage;

pub use self::{
    error::StorageError,
    key::StorageKey,
    storage::{Storage, Upload},
};
