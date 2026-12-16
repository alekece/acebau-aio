//! Deletions that give what refers to the deleted item another item of its kind.

use std::future::Future;

use thiserror::Error;

use crate::{Entity, Error, Handle, Item, ReadOnlyRepository, Repository, handle::AsRepository};

/// Why a replacement cannot take the place of a deleted item.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ReplacementError {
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

/// The stored values of `E` whose deletion can give what refers to them another value of `E` instead.
pub trait Replace<E: Entity>: Repository<E> {
    /// Gives every item referring to the record `id` the record `replacement_id` instead, then deletes the record for
    /// good as [`Repository::delete`] does, in one transaction: nothing changes when it fails. Fails with
    /// [`Error::NotFound`] when the record does not exist, and with [`Error::InvalidValue`] holding a
    /// [`ReplacementError`] when the replacement cannot take its place.
    fn delete_replacing(&mut self, id: E::Id, replacement_id: E::Id) -> impl Future<Output = Result<(), Error>> + Send;
}

impl<C: ReadOnlyRepository<E> + Send, E: Entity> Handle<'_, C, E, AsRepository>
where
    E::Id: Copy + PartialEq + Send,
{
    /// Checks that the record `id` exists and that `replacement_id` is another record of its kind. Fails with
    /// [`Error::NotFound`] when the record does not exist, and with [`ReplacementError::Unknown`] when the replacement
    /// is the record itself or does not exist.
    pub(crate) async fn ensure_replaceable(mut self, id: E::Id, replacement_id: E::Id) -> Result<(), Error> {
        ReadOnlyRepository::<E>::ensure_exists(&mut **self, id).await?;

        if replacement_id == id {
            return Err(ReplacementError::Unknown.into());
        }

        match ReadOnlyRepository::<E>::ensure_exists(&mut **self, replacement_id).await {
            Err(Error::NotFound) => Err(ReplacementError::Unknown.into()),
            result => result,
        }
    }
}
