//! REST API of the Acebau back office, described by an OpenAPI document.

mod api;
mod book;
mod buffered_body;
mod config;
mod cross_origin;
mod error;
mod evidence;
mod export;
mod file;
mod json;
mod language;
mod multipart;
mod path;
mod query;
mod response;
mod retry;
mod routes;
#[cfg(test)]
mod testing;
mod time;

pub use crate::{
    api::Api,
    buffered_body::{BufferBody, BufferBodyLayer},
    config::{ApiConfig, DatabaseConfig, FilesConfig},
    error::Error,
    retry::{Backoff, RetryPolicy},
    routes::Routes,
};
