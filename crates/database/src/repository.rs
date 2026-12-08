use std::future::Future;

use crate::{DatabaseError, Record};

/// The stored values of type `T`, each in a [`Record`].
pub trait Repository<T> {
    /// Every record, in the type's natural order, such as by name.
    fn fetch_all(&self) -> impl Future<Output = Result<Vec<Record<T>>, DatabaseError>> + Send;

    /// The record `id`. Fails with [`DatabaseError::NotFound`] when it does not exist.
    fn fetch_by_id(&self, id: i64) -> impl Future<Output = Result<Record<T>, DatabaseError>> + Send;

    /// Stores `value` as a new record. Fails with [`DatabaseError::NameTaken`] when another record has its name.
    fn insert(&self, value: &T) -> impl Future<Output = Result<Record<T>, DatabaseError>> + Send;

    /// Replaces the value of the record `id`. Fails with [`DatabaseError::NotFound`] when it does not exist, and
    /// with [`DatabaseError::NameTaken`] when another record has the new name.
    fn update(&self, id: i64, value: &T) -> impl Future<Output = Result<Record<T>, DatabaseError>> + Send;

    /// Deletes the record `id` for good. Fails with [`DatabaseError::NotFound`] when it does not exist.
    fn delete(&self, id: i64) -> impl Future<Output = Result<(), DatabaseError>> + Send;
}
