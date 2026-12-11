use std::{future::Future, num::NonZeroUsize};

use crate::{
    Connection, Entity, Error, Expandable, Expanded, Identity, IsolationLevel, Page, PageQuery, Record, Transaction,
};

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

    /// The values `ids` name that exist, each once, in the type's natural order.
    fn fetch_many(&mut self, ids: &[T::Id]) -> impl Future<Output = Result<Vec<Record<T>>, Error>> + Send;

    /// How many values there are.
    fn count(&mut self) -> impl Future<Output = Result<usize, Error>> + Send;

    /// At most `size` values from the `offset`-th, in the type's natural order.
    fn fetch_scan(
        &mut self,
        offset: usize,
        size: NonZeroUsize,
    ) -> impl Future<Output = Result<Vec<Record<T>>, Error>> + Send;

    /// The values `query` asks for, in the type's natural order, with how many values there are: every value, as
    /// the last page, or a page of them, which sees the same values as its count. Fails with
    /// [`Error::IsolationLevel`] when it asks for a page inside a transaction weaker than repeatable read.
    fn fetch_page(&mut self, query: PageQuery) -> impl Future<Output = Result<Page<Record<T>>, Error>> + Send
    where
        Self: Connection,
        T: Send,
        T::Id: Send,
        for<'t> Transaction<'t>: ReadOnlyRepository<T>,
    {
        async move {
            match query {
                PageQuery::All => {
                    let records = self.fetch_all().await?;
                    let total = records.len();

                    Ok(Page::new(records, 0, total))
                }
                PageQuery::Page { limit, offset } => {
                    let mut transaction = self.begin_with(IsolationLevel::RepeatableRead).await?;
                    let total = ReadOnlyRepository::<T>::count(&mut transaction).await?;
                    let records = ReadOnlyRepository::<T>::fetch_scan(&mut transaction, offset, limit).await?;

                    transaction.commit().await?;

                    Ok(Page::new(records, offset, total))
                }
            }
        }
    }
}

/// The value of type `T` stored at most once.
pub trait Singleton<T> {
    /// The fields that a client may change.
    type Patch: Send;

    /// The stored value, or its default when none is stored yet.
    fn fetch(&mut self) -> impl Future<Output = Result<T, Error>> + Send;

    /// Changes the fields `patch` holds and keeps the others, atomically: concurrent changes of other fields are
    /// kept. Answers the value as stored.
    fn update(&mut self, patch: Self::Patch) -> impl Future<Output = Result<T, Error>> + Send;

    /// Stores `value` when none is stored yet, and otherwise keeps the stored one.
    fn insert_if_new(&mut self, value: &T) -> impl Future<Output = Result<(), Error>> + Send;
}

/// The values of type `T` that have no identity of their own, read only.
pub trait View<T> {
    /// What narrows down the values to find; its default keeps every value.
    type Filter: Default + Send;

    /// The values `filter` keeps, in the type's natural order.
    fn find(&mut self, filter: Self::Filter) -> impl Future<Output = Result<Vec<T>, Error>> + Send;

    /// Every value, in the type's natural order.
    fn fetch_all(&mut self) -> impl Future<Output = Result<Vec<T>, Error>> + Send {
        self.find(Self::Filter::default())
    }
}

/// The stored records of type `E`, read and written.
pub trait Repository<E: Entity>: ReadOnlyRepository<E> {
    /// Stores a new record. Fails with [`Error::UniqueViolation`] when it would duplicate a unique value, such as a
    /// name, and [`Error::ForeignKeyViolation`] when it refers to a record that does not exist.
    fn insert(&mut self, new: &E::New) -> impl Future<Output = Result<Record<E>, Error>> + Send;

    /// Changes the fields of the record `id` that `patch` holds and keeps the others, atomically: concurrent updates
    /// of other fields are kept. Fails with [`Error::NotFound`] when it does not exist, [`Error::InvalidValue`] when
    /// the changed record breaks one of its rules, and as [`Repository::insert`] does.
    fn update(&mut self, id: E::Id, patch: E::Patch) -> impl Future<Output = Result<Record<E>, Error>> + Send;

    /// Deletes the record `id` for good. Fails with [`Error::NotFound`] when it does not exist.
    fn delete(&mut self, id: E::Id) -> impl Future<Output = Result<(), Error>> + Send;

    /// Stores a new record and reads it back expanded; nothing is stored when it cannot be read. Fails as
    /// [`Repository::insert`] does.
    fn insert_then_expand(&mut self, new: &E::New) -> impl Future<Output = Result<Record<Expanded<E>>, Error>> + Send
    where
        Self: Connection,
        E: Expandable + Send,
        E::New: Sync,
        E::Id: Send,
        E::Metadata: Send,
        for<'t> Transaction<'t>: Repository<E> + ReadOnlyRepository<Expanded<E>>,
    {
        async move {
            let mut transaction = self.begin().await?;
            let id = Repository::<E>::insert(&mut transaction, new).await?.id;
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
        Self: Connection,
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
