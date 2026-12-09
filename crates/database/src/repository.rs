use std::future::Future;

use crate::{
    DatabaseError,
    models::{Entity, Record, Validated},
};

/// The stored records of type `E`.
pub trait Repository<E: Entity> {
    /// Every record, in the type's natural order, such as by name.
    fn fetch_all(&self) -> impl Future<Output = Result<Vec<Record<E>>, DatabaseError>> + Send;

    /// The record `id`. Fails with [`DatabaseError::NotFound`] when it does not exist.
    fn fetch_by_id(&self, id: E::Id) -> impl Future<Output = Result<Record<E>, DatabaseError>> + Send;

    /// Stores a new record. Fails with [`DatabaseError::NameTaken`] when another record has its name.
    fn insert(&self, entity: &Validated<E>) -> impl Future<Output = Result<Record<E>, DatabaseError>> + Send;

    /// Patches `id` atomically and writes the resulting validated entity. Fails with [`DatabaseError::NotFound`]
    /// when it does not exist and [`DatabaseError::NameTaken`] when another record has the new name.
    fn update(&self, id: E::Id, patch: E::Patch) -> impl Future<Output = Result<Record<E>, DatabaseError>> + Send;

    /// Deletes the record `id` for good. Fails with [`DatabaseError::NotFound`] when it does not exist.
    fn delete(&self, id: E::Id) -> impl Future<Output = Result<(), DatabaseError>> + Send;
}
