//! The data model of the Acebau back office and its PostgreSQL storage: the records, the types that keep their
//! fields valid, the migrations, the queries and the calculations on the records.
//!
//! The `serde` feature reads and writes the model types, and the `utoipa` feature describes them in OpenAPI
//! documents.

#![recursion_limit = "256"]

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
mod stored;
#[cfg(test)]
mod testing;
pub mod types;
pub mod views;

use sqlx::migrate::Migrator;

pub use crate::{
    child::{Child, ChildOf, Children},
    database::{Connection, Database, DatabaseOptions, Executor, Transaction},
    entity::{Apply, Entity, Identity, Validated},
    error::{Error, UniqueViolationKind},
    expand::{Expandable, Expanded},
    handle::Handle,
    impact::{DeletionImpact, Effect, Item, ItemKind, Parent, ReferenceField},
    isolation::IsolationLevel,
    page::{OffsetWithoutLimitError, Page, PageQuery},
    record::Record,
    replacement::ReplacementError,
    repository::{ReadOnlyRepository, Repository},
    singleton::Singleton,
    sql::TryFromSql,
    stored::{Change, Writes},
    views::View,
};
pub(crate) use crate::{
    sql::SqlCompat,
    stored::{Previous, Stored},
};

/// The migrations that bring a database to the current schema. They only add to it.
pub static MIGRATOR: Migrator = sqlx::migrate!();
