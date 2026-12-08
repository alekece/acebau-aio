use std::future::Future;

use crate::{DatabaseError, Record};

/// The stored values of type `T`, each read in a [`Record`] of `Stored`: the value itself, or the value with what
/// the database keeps alongside it, such as a machine with its state, model and environment.
pub trait Repository<T, Stored = T> {
    /// Every record, in the type's natural order, such as by name.
    fn fetch_all(&self) -> impl Future<Output = Result<Vec<Record<Stored>>, DatabaseError>> + Send;

    /// The record `id`. Fails with [`DatabaseError::NotFound`] when it does not exist.
    fn fetch_by_id(&self, id: i64) -> impl Future<Output = Result<Record<Stored>, DatabaseError>> + Send;

    /// Stores `value` as a new record. Fails with [`DatabaseError::NameTaken`] when another record has its name,
    /// and with [`DatabaseError::UnknownReference`] when a record it refers to does not exist.
    fn insert(&self, value: &T) -> impl Future<Output = Result<Record<Stored>, DatabaseError>> + Send;

    /// Replaces the value of the record `id`. Fails with [`DatabaseError::NotFound`] when it does not exist, with
    /// [`DatabaseError::NameTaken`] when another record has the new name, and with
    /// [`DatabaseError::UnknownReference`] when a record it refers to does not exist.
    fn update(&self, id: i64, value: &T) -> impl Future<Output = Result<Record<Stored>, DatabaseError>> + Send;

    /// Deletes the record `id` for good. Fails with [`DatabaseError::NotFound`] when it does not exist.
    fn delete(&self, id: i64) -> impl Future<Output = Result<(), DatabaseError>> + Send;
}
