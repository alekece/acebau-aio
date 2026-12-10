use std::future::Future;

use crate::{Entity, Error, Record, Validated};

/// The stored records of type `E`.
pub trait Repository<E: Entity> {
    /// What narrows down the records to find; its default keeps every record.
    type Filter: Default + Send;

    /// The records `filter` keeps, in the type's natural order.
    fn find(&self, filter: Self::Filter) -> impl Future<Output = Result<Vec<Record<E>>, Error>> + Send;

    /// Every record, in the type's natural order, such as by name.
    fn fetch_all(&self) -> impl Future<Output = Result<Vec<Record<E>>, Error>> + Send {
        self.find(Self::Filter::default())
    }

    /// The record `id`. Fails with [`Error::NotFound`] when it does not exist.
    fn fetch_by_id(&self, id: E::Id) -> impl Future<Output = Result<Record<E>, Error>> + Send;

    /// Stores a new record. Fails with [`Error::UniqueViolation`] when another record has its name.
    fn insert(&self, entity: &Validated<E>) -> impl Future<Output = Result<Record<E>, Error>> + Send;

    /// Patches `id` atomically and writes the resulting validated entity. Fails with [`Error::NotFound`]
    /// when it does not exist and [`Error::UniqueViolation`] when another record has the new name.
    fn update(&self, id: E::Id, patch: E::Patch) -> impl Future<Output = Result<Record<E>, Error>> + Send;

    /// Deletes the record `id` for good. Fails with [`Error::NotFound`] when it does not exist.
    fn delete(&self, id: E::Id) -> impl Future<Output = Result<(), Error>> + Send;
}
