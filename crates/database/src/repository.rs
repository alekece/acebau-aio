use std::future::Future;

use crate::{Entity, Error, Executor, Record, Transaction, Validated};

/// The stored values of type `T`, read only: records, or records expanded with what is read beside them.
pub trait ReadOnlyRepository<T> {
    /// What identifies a value.
    type Id;
    /// What narrows down the values to find; its default keeps every value.
    type Filter: Default + Send;

    /// The values `filter` keeps, in the type's natural order.
    fn find(&mut self, filter: Self::Filter) -> impl Future<Output = Result<Vec<T>, Error>> + Send;

    /// Every value, in the type's natural order, such as by name.
    fn fetch_all(&mut self) -> impl Future<Output = Result<Vec<T>, Error>> + Send {
        self.find(Self::Filter::default())
    }

    /// The value `id`. Fails with [`Error::NotFound`] when it does not exist.
    fn fetch_by_id(&mut self, id: Self::Id) -> impl Future<Output = Result<T, Error>> + Send;
}

/// The stored records of type `E`, read and written.
pub trait Repository<E: Entity>: ReadOnlyRepository<Record<E>, Id = E::Id> {
    /// Stores a new record. Fails with [`Error::UniqueViolation`] when another record has its name.
    fn insert(&mut self, entity: &Validated<E>) -> impl Future<Output = Result<Record<E>, Error>> + Send;

    /// Patches `id` atomically and writes the resulting validated entity. Fails with [`Error::NotFound`]
    /// when it does not exist and [`Error::UniqueViolation`] when another record has the new name.
    fn update(&mut self, id: E::Id, patch: E::Patch) -> impl Future<Output = Result<Record<E>, Error>> + Send;

    /// Deletes the record `id` for good. Fails with [`Error::NotFound`] when it does not exist.
    fn delete(&mut self, id: E::Id) -> impl Future<Output = Result<(), Error>> + Send;

    /// Stores a new record and reads it back as `T` in the same transaction, so it is stored only when it can be
    /// read. Fails as [`Repository::insert`] does.
    fn insert_then_fetch<T>(&mut self, entity: &Validated<E>) -> impl Future<Output = Result<T, Error>> + Send
    where
        Self: Executor,
        T: Send,
        E: Sync,
        E::Id: Send,
        for<'t> Transaction<'t>: Repository<E> + ReadOnlyRepository<T, Id = E::Id>,
    {
        async move {
            let mut transaction = self.begin().await?;
            let id = Repository::<E>::insert(&mut transaction, entity).await?.id;
            let fetched = ReadOnlyRepository::<T>::fetch_by_id(&mut transaction, id).await?;

            transaction.commit().await?;

            Ok(fetched)
        }
    }

    /// Patches `id` and reads it back as `T` in the same transaction, so it changes only when it can be read. Fails
    /// as [`Repository::update`] does.
    fn update_then_fetch<T>(&mut self, id: E::Id, patch: E::Patch) -> impl Future<Output = Result<T, Error>> + Send
    where
        Self: Executor,
        T: Send,
        E::Id: Clone + Send,
        E::Patch: Send,
        for<'t> Transaction<'t>: Repository<E> + ReadOnlyRepository<T, Id = E::Id>,
    {
        async move {
            let mut transaction = self.begin().await?;

            Repository::<E>::update(&mut transaction, id.clone(), patch).await?;

            let fetched = ReadOnlyRepository::<T>::fetch_by_id(&mut transaction, id).await?;

            transaction.commit().await?;

            Ok(fetched)
        }
    }
}
