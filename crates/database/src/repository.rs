use std::{future::Future, num::NonZeroUsize};

use crate::{
    Connection, DeletionImpact, Entity, Error, Expandable, Expanded, Identity, IsolationLevel, Page, PageQuery, Record,
    Transaction,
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

    /// Fails with [`Error::NotFound`] when the value `id` does not exist.
    fn ensure_exists(&mut self, id: T::Id) -> impl Future<Output = Result<(), Error>> + Send
    where
        Self: Send,
        T::Id: Send,
    {
        async move {
            self.fetch_by_id(id).await?;

            Ok(())
        }
    }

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
                    let total = transaction.repository::<T>().count().await?;
                    let records = transaction.repository::<T>().fetch_scan(offset, limit).await?;

                    transaction.commit().await?;

                    Ok(Page::new(records, offset, total))
                }
            }
        }
    }
}

/// The stored records of type `E`, read and written.
pub trait Repository<E: Entity>: ReadOnlyRepository<E> + Connection {
    /// Related rows that must agree with this insertion or replacement, read in its transaction.
    fn context(
        &mut self,
        _row: &E,
        _stored: Option<&Record<E>>,
    ) -> impl Future<Output = Result<E::Context, Error>> + Send {
        std::future::ready(Ok(E::Context::default()))
    }

    /// Validates the complete row against the data visible in this transaction.
    fn validate_row(
        &mut self,
        row: E,
        stored: Option<&Record<E>>,
    ) -> impl Future<Output = Result<crate::Validated<E>, Error>> + Send {
        async move {
            let context = self.context(&row, stored).await?;
            row.validate(&context)
        }
    }

    /// The current row, locked until commit. Fails with [`Error::NotFound`] if it does not exist.
    fn lock(&mut self, id: E::Id) -> impl Future<Output = Result<E, Error>> + Send;

    /// Inserts the validated row after checking its references and uniqueness.
    fn insert(&mut self, row: crate::Validated<E>) -> impl Future<Output = Result<Record<E>, Error>> + Send;

    /// Replaces the row `id` and returns what the change releases for cleanup. Fails with [`Error::NotFound`]
    /// for a missing row, or as [`Self::insert`] does when the replacement breaks a rule.
    fn update(
        &mut self,
        id: E::Id,
        row: crate::Validated<E>,
    ) -> impl Future<Output = Result<(Record<E>, E::Effect), Error>> + Send;

    /// Applies changes to the locked row and checks its rules before updating it. Fails as [`Self::update`] does.
    fn patch(
        &mut self,
        id: E::Id,
        patch: E::Patch,
    ) -> impl Future<Output = Result<(Record<E>, E::Effect), Error>> + Send
    where
        for<'t> Transaction<'t>: Repository<E>,
    {
        async move {
            let mut transaction = self.begin().await?;
            let stored = Repository::<E>::lock(&mut transaction, id).await?;
            let stored = Record { id, data: stored };
            let candidate = stored.data.clone().apply(patch, &mut transaction).await?;
            let row = Repository::<E>::validate_row(&mut transaction, candidate, Some(&stored)).await?;
            let changed = Repository::<E>::update(&mut transaction, id, row).await?;
            transaction.commit().await?;
            Ok(changed)
        }
    }

    /// Deletes the record `id` for good. Fails with [`Error::NotFound`] when it does not exist.
    fn delete(&mut self, id: E::Id) -> impl Future<Output = Result<(), Error>> + Send;

    /// What deleting the record `id` deletes with it, each item with what it takes along, by kind then label: by
    /// default nothing, so a type whose deletion touches no other record need not implement it. Fails with
    /// [`Error::NotFound`] when it does not exist, and may fail with [`Error::IsolationLevel`] inside a transaction
    /// weaker than repeatable read.
    fn deletion_impact(&mut self, id: E::Id) -> impl Future<Output = Result<Vec<DeletionImpact>, Error>> + Send
    where
        Self: Send,
        E::Id: Send,
    {
        async move {
            self.ensure_exists(id).await?;

            Ok(Vec::new())
        }
    }

    /// Gives every item referring to the record `id` the record `replacement_id` instead, then deletes the record for
    /// good as [`Repository::delete`] does, in one transaction: nothing changes when it fails. By default nothing
    /// refers to it, so a type whose records nothing refers to need not implement it. Fails with [`Error::NotFound`]
    /// when the record does not exist, and with [`Error::Replacement`] when the replacement cannot take its place.
    fn replace(&mut self, id: E::Id, replacement_id: E::Id) -> impl Future<Output = Result<(), Error>> + Send
    where
        Self: Connection,
        E::Id: Copy + PartialEq + Send,
        for<'t> Transaction<'t>: Repository<E>,
    {
        async move {
            let mut transaction = self.begin().await?;

            transaction.repository::<E>().replacement(id, replacement_id).await?;
            transaction.repository::<E>().delete(id).await?;
            transaction.commit().await
        }
    }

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
            let id = transaction.repository::<E>().insert(new).await?.id;
            let expanded = transaction.repository::<Expanded<E>>().fetch_by_id(id).await?;

            transaction.commit().await?;

            Ok(expanded)
        }
    }

    /// Changes the record `id` and reads it back expanded; nothing changes when it cannot be read. Fails as
    /// [`Repository::patch`] does.
    fn patch_then_expand(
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

            transaction.repository::<E>().patch(id, patch).await?;

            let expanded = transaction.repository::<Expanded<E>>().fetch_by_id(id).await?;

            transaction.commit().await?;

            Ok(expanded)
        }
    }
}
