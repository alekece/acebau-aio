//! The data model of the Acebau back office and its PostgreSQL storage: the records, the types that keep their
//! fields valid, the migrations, the queries and the calculations on the records.
//!
//! The `serde` feature reads and writes the model types, and the `utoipa` feature describes them in OpenAPI
//! documents.

mod database;
mod entity;
mod error;
mod expand;
pub mod models;
mod page;
mod record;
mod repository;
mod sql;
pub mod types;

use sqlx::migrate::Migrator;

pub(crate) use crate::page::BigintCount;
pub use crate::{
    database::{Database, DatabaseOptions, Executor, Transaction},
    entity::{Apply, Entity, Identity, Validated},
    error::Error,
    expand::{Expandable, Expanded},
    page::{OffsetWithoutLimit, Page, PageParams, PageQuery},
    record::Record,
    repository::{ReadOnlyRepository, Repository, View},
    sql::TryFromSql,
};

/// The migrations that bring a database to the current schema. They only add to it.
pub static MIGRATOR: Migrator = sqlx::migrate!();
