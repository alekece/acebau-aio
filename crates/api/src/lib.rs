//! REST API of the Acebau back office, described by an OpenAPI document.

mod api;
mod config;
mod error;
mod files;
mod json;
mod multipart;
mod path;
mod query;
mod response;
mod routes;
#[cfg(test)]
mod testing;
mod time;

pub use crate::{
    api::Api,
    config::{ApiConfig, DataSizeSetting, DatabaseConfig, FilesConfig},
    error::Error,
    routes::Routes,
};
