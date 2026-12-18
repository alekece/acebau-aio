//! Deletions that give what refers to the deleted item another item of its kind.

use std::future::Future;

use sqlx::{PgExecutor, Postgres, SqlSafeStr};
use thiserror::Error;

use crate::{Entity, Error, Handle, Item, ReadOnlyRepository, handle::AsRepository, impact::ItemRow};

/// Why a replacement cannot take the place of a deleted item.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ReplacementError {
    /// These items would be deleted unless a replacement takes their place.
    #[error("items would be deleted unless a replacement takes their place")]
    Required(Vec<Item>),
    /// The replacement is not another existing item of the deleted item's kind.
    #[error("the replacement is not another item of the deleted item's kind")]
    Unknown,
    /// The replacement counts quantities in another unit than these items, which refer to the deleted item.
    #[error("the replacement is counted in another unit than the items referring to the deleted item")]
    OtherUnit(Vec<Item>),
    /// These items, which refer to the deleted item, would duplicate items of the replacement.
    #[error("items referring to the deleted item would duplicate items of the replacement")]
    Duplicates(Vec<Item>),
}

/// The item `replacement_id` checked to take the place of the deleted item `id`.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Replacement<Id> {
    id: Id,
    replacement_id: Id,
}

impl<Id: PartialEq> Replacement<Id> {
    /// The item `replacement_id` taking the place of the item `id`, once `found`, which looks the replacement up among
    /// the items that can take its place, succeeds. Fails with [`ReplacementError::Unknown`] when the replacement is
    /// the item itself or `found` fails with [`Error::NotFound`], and as `found` does otherwise.
    pub(crate) async fn check<T>(
        id: Id,
        replacement_id: Id,
        found: impl Future<Output = Result<T, Error>>,
    ) -> Result<Self, Error> {
        if replacement_id == id {
            return Err(ReplacementError::Unknown.into());
        }

        match found.await {
            Ok(_) => Ok(Self { id, replacement_id }),
            Err(Error::NotFound) => Err(ReplacementError::Unknown.into()),
            Err(error) => Err(error),
        }
    }
}

impl<Id> Replacement<Id>
where
    Id: Send + for<'q> sqlx::Encode<'q, Postgres> + sqlx::Type<Postgres>,
{
    /// Fails with [`ReplacementError::Duplicates`] naming the items `query` reads, when it reads any. The query reads
    /// items as [`ItemRow`] does, with the deleted item as `$1` and the replacement as `$2`.
    pub(crate) async fn refuse_duplicates<'e>(
        self,
        executor: impl PgExecutor<'e>,
        query: impl SqlSafeStr,
    ) -> Result<(), Error> {
        let rows: Vec<ItemRow> = sqlx::query_as(query)
            .bind(self.id)
            .bind(self.replacement_id)
            .fetch_all(executor)
            .await?;

        if rows.is_empty() {
            return Ok(());
        }

        Err(ReplacementError::Duplicates(rows.into_iter().map(Item::from).collect()).into())
    }
}

impl<C: ReadOnlyRepository<E> + Send, E: Entity> Handle<'_, C, E, AsRepository>
where
    E::Id: Copy + PartialEq + Send,
{
    /// The record `replacement_id` taking the place of the record `id`. Fails with [`Error::NotFound`] when the record
    /// does not exist, and with [`ReplacementError::Unknown`] when the replacement is the record itself or does not
    /// exist.
    pub(crate) async fn replacement(mut self, id: E::Id, replacement_id: E::Id) -> Result<Replacement<E::Id>, Error> {
        ReadOnlyRepository::<E>::ensure_exists(&mut **self, id).await?;

        let found = ReadOnlyRepository::<E>::ensure_exists(&mut **self, replacement_id);

        Replacement::check(id, replacement_id, found).await
    }
}
