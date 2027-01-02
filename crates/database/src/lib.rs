//! The data model of the Acebau back office and its PostgreSQL storage: the records, the types that keep their
//! fields valid, the migrations, the queries and the calculations on the records.
//!
//! The `serde` feature reads and writes the model types, and the `utoipa` feature describes them in OpenAPI
//! documents.

mod child;
mod database;
mod entity;
mod error;
mod expand;
pub mod handle;
mod impact;
mod isolation;
pub mod models;
mod page;
mod record;
mod replacement;
mod repository;
#[cfg(feature = "serde")]
pub mod serde;
mod singleton;
mod sql;
#[cfg(test)]
mod testing;
pub mod types;
mod version;
pub mod views;

use sqlx::migrate::Migrator;

pub use crate::{
    child::{Child, ChildOf},
    database::{Connection, Database, DatabaseOptions, Executor, Transaction},
    entity::{Apply, CopyFrom, Entity, Identity, TryPatch, Validated},
    error::{Error, UniqueViolationKind},
    expand::{Expandable, Expanded},
    handle::Handle,
    impact::{DeletionImpact, Effect, Item, ItemKind, Parent, ReferenceField},
    isolation::IsolationLevel,
    page::{OffsetWithoutLimitError, Page, PageQuery},
    record::Record,
    replacement::ReplacementError,
    repository::{PreviewDeletion, ReadOnlyRepository, Replace, Repository},
    singleton::Singleton,
    sql::TryFromSql,
    views::{Selection, SummarizedView, View},
};
pub(crate) use crate::{sql::SqlCompat, version::Versioned};

/// The migrations that bring a database to the current schema. They only add to it.
pub static MIGRATOR: Migrator = sqlx::migrate!();
