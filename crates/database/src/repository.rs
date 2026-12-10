use std::future::Future;

use crate::{Entity, Error, Executor, Expandable, Expanded, Identity, Record, Transaction, Validated};

/// The stored values of type `T`, read only: entities, or entities expanded with what is read beside them.
pub trait ReadOnlyRepository<T: Identity> {
    /// What narrows down the values to find; its default keeps every value.
    type Filter: Default + Send;

    /// The values `filter` keeps, in the type's natural order.
    fn find(&mut self, filter: Self::Filter) -> impl Future<Output = Result<Vec<Record<T>>, Error>> + Send;

    /// Every value, in the type's natural order, such as by name.
    fn fetch_all(&mut self) -> impl Future<Output = Result<Vec<Record<T>>, Error>> + Send {
        self.find(Self::Filter::default())
    }

    /// The value `id`. Fails with [`Error::NotFound`] when it does not exist.
    fn fetch_by_id(&mut self, id: T::Id) -> impl Future<Output = Result<Record<T>, Error>> + Send;
}

/// The values of type `T` that have no identity of their own, read only.
pub trait View<T> {
    /// What narrows down the values to find; its default keeps every value.
    type Filter: Default + Send;

    /// The values `filter` keeps, in the type's natural order.
    fn find(&mut self, filter: Self::Filter) -> impl Future<Output = Result<Vec<T>, Error>> + Send;
}

/// The stored records of type `E`, read and written.
pub trait Repository<E: Entity>: ReadOnlyRepository<E> {
    /// Stores a new record. Fails with [`Error::UniqueViolation`] when it would duplicate a unique value, such as a
    /// name, and [`Error::ForeignKeyViolation`] when it refers to a record that does not exist.
    fn insert(&mut self, entity: &Validated<E>) -> impl Future<Output = Result<Record<E>, Error>> + Send;

    /// Changes the fields of the record `id` that `patch` holds and keeps the others, atomically: concurrent updates
    /// of other fields are kept. Fails with [`Error::NotFound`] when it does not exist, [`Error::InvalidValue`] when
    /// the changed record breaks one of its rules, and as [`Repository::insert`] does.
    fn update(&mut self, id: E::Id, patch: E::Patch) -> impl Future<Output = Result<Record<E>, Error>> + Send;

    /// Deletes the record `id` for good. Fails with [`Error::NotFound`] when it does not exist.
    fn delete(&mut self, id: E::Id) -> impl Future<Output = Result<(), Error>> + Send;

    /// Stores a new record and reads it back expanded; nothing is stored when it cannot be read. Fails as
    /// [`Repository::insert`] does.
    fn insert_then_expand(
        &mut self,
        entity: &Validated<E>,
    ) -> impl Future<Output = Result<Record<Expanded<E>>, Error>> + Send
    where
        Self: Executor,
        E: Expandable + Send + Sync,
        E::Id: Send,
        E::Metadata: Send,
        for<'t> Transaction<'t>: Repository<E> + ReadOnlyRepository<Expanded<E>>,
    {
        async move {
            let mut transaction = self.begin().await?;
            let id = Repository::<E>::insert(&mut transaction, entity).await?.id;
            let expanded = ReadOnlyRepository::<Expanded<E>>::fetch_by_id(&mut transaction, id).await?;

            transaction.commit().await?;

            Ok(expanded)
        }
    }

    /// Changes the record `id` and reads it back expanded; nothing changes when it cannot be read. Fails as
    /// [`Repository::update`] does.
    fn update_then_expand(
        &mut self,
        id: E::Id,
        patch: E::Patch,
    ) -> impl Future<Output = Result<Record<Expanded<E>>, Error>> + Send
    where
        Self: Executor,
        E: Expandable + Send,
        E::Id: Clone + Send,
        E::Patch: Send,
        E::Metadata: Send,
        for<'t> Transaction<'t>: Repository<E> + ReadOnlyRepository<Expanded<E>>,
    {
        async move {
            let mut transaction = self.begin().await?;

            Repository::<E>::update(&mut transaction, id.clone(), patch).await?;

            let expanded = ReadOnlyRepository::<Expanded<E>>::fetch_by_id(&mut transaction, id).await?;

            transaction.commit().await?;

            Ok(expanded)
        }
    }
}
