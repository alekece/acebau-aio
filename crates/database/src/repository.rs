use std::future::Future;

use acebau_core::Record;

use crate::DatabaseError;

/// The stored records of type `T`.
pub trait Repository<T: Record> {
    /// Every record, in the type's natural order, such as by name.
    fn fetch_all(&self) -> impl Future<Output = Result<Vec<T>, DatabaseError>> + Send;

    /// The record `id`. Fails with [`DatabaseError::NotFound`] when it does not exist.
    fn fetch_by_id(&self, id: T::Id) -> impl Future<Output = Result<T, DatabaseError>> + Send;

    /// Stores a new record. Fails with [`DatabaseError::NameTaken`] when another record has its name.
    fn insert(&self, new: &T::New) -> impl Future<Output = Result<T, DatabaseError>> + Send;

    /// Changes the fields `changeset` holds in the record `id`, in one statement, and keeps the others; an empty
    /// changeset changes nothing. Fails with [`DatabaseError::NotFound`] when the record does not exist, and with
    /// [`DatabaseError::NameTaken`] when another record has the new name.
    fn update(&self, id: T::Id, changeset: &T::Changeset) -> impl Future<Output = Result<T, DatabaseError>> + Send;

    /// Deletes the record `id` for good. Fails with [`DatabaseError::NotFound`] when it does not exist.
    fn delete(&self, id: T::Id) -> impl Future<Output = Result<(), DatabaseError>> + Send;
}
