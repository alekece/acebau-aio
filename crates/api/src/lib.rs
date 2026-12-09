//! REST API of the Acebau back office, described by an OpenAPI document.

mod api;
mod config;
mod error;
mod json;
mod path;
mod query;
mod response;
mod routes;
#[cfg(test)]
mod test;
mod time;

pub use crate::{
    api::Api,
    config::{ApiConfig, DatabaseConfig, MachineSettings},
    error::Error,
};
