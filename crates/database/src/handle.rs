//! A connection narrowed to the values of one type, and the kinds of access it gives to them.

use std::{future::Future, marker::PhantomData, num::NonZeroUsize};

use derive_more::{Deref, DerefMut};

use crate::{
    Child, ChildOf, Connection, CopyFrom, DeletionImpact, Entity, Error, Expandable, Expanded, Identity,
    IsolationLevel, Page, PageQuery, PreviewDeletion, ReadOnlyRepository, Record, Replace, Repository, Selection,
    Singleton, SummarizedView, Transaction, Validated, View, replacement::Replacement,
};

/// Access to the values of type `T` through their repository: read them, and write them when they are entities.
pub enum AsRepository {}

/// Access to the values of type `T` through their view.
pub enum AsView {}

/// Access to the value of type `T` stored at most once.
pub enum AsSingleton {}

/// A connection narrowed to the values of type `T`, with the access `K` gives to them: [`AsRepository`], [`AsView`]
/// or [`AsSingleton`].
#[derive(Deref, DerefMut)]
pub struct Handle<'a, C, T, K> {
    #[deref]
    #[deref_mut]
    connection: &'a mut C,
    access: PhantomData<fn() -> (T, K)>,
}

impl<'a, C, T, K> Handle<'a, C, T, K> {
    /// `connection` narrowed to the values of type `T`, with the access `K` gives to them.
    pub(crate) fn new(connection: &'a mut C) -> Self {
        Self {
            connection,
            access: PhantomData,
        }
    }
}

impl<'a, C, E: Entity> Handle<'a, C, E, AsRepository> {
    /// The children of the parent `parent_id`, a record of the entity `P`.
    pub fn child<P: Entity>(self, parent_id: P::Id) -> Child<'a, C, E, P>
    where
        E: ChildOf<P>,
    {
        Child::new(self.connection, parent_id)
    }
}

impl<'a, C, E: Expandable> Handle<'a, C, E, AsRepository> {
    /// The repository of these entities, read and written expanded.
    pub fn expand(self) -> Handle<'a, C, Expanded<E>, AsRepository> {
        Handle::new(self.connection)
    }
}

impl<C: ReadOnlyRepository<T>, T: Identity> Handle<'_, C, T, AsRepository> {
    /// See [`ReadOnlyRepository::find`].
    pub fn find(self, filter: C::Filter) -> impl Future<Output = Result<Vec<Record<T>>, Error>> + Send {
        self.connection.find(filter)
    }

    /// See [`ReadOnlyRepository::fetch_all`].
    pub fn fetch_all(self) -> impl Future<Output = Result<Vec<Record<T>>, Error>> + Send {
        self.connection.fetch_all()
    }

    /// See [`ReadOnlyRepository::fetch_by_id`].
    pub fn fetch_by_id(self, id: T::Id) -> impl Future<Output = Result<Record<T>, Error>> + Send
    where
        C: Connection,
    {
        self.connection.fetch_by_id(id)
    }

    /// See [`ReadOnlyRepository::ensure_exists`].
    pub fn ensure_exists(self, id: T::Id) -> impl Future<Output = Result<(), Error>> + Send
    where
        C: Connection,
    {
        self.connection.ensure_exists(id)
    }

    /// See [`ReadOnlyRepository::fetch_many`].
    pub fn fetch_many(self, ids: &[T::Id]) -> impl Future<Output = Result<Vec<Record<T>>, Error>> + Send
    where
        C: Connection,
    {
        self.connection.fetch_many(ids)
    }

    /// See [`ReadOnlyRepository::count`].
    pub fn count(self) -> impl Future<Output = Result<usize, Error>> + Send
    where
        C: Connection,
    {
        self.connection.count()
    }

    /// See [`ReadOnlyRepository::fetch_scan`].
    pub fn fetch_scan(
        self,
        offset: usize,
        size: NonZeroUsize,
    ) -> impl Future<Output = Result<Vec<Record<T>>, Error>> + Send
    where
        C: Connection,
    {
        self.connection.fetch_scan(offset, size)
    }

    /// See [`ReadOnlyRepository::fetch_page`].
    pub fn fetch_page(self, query: PageQuery) -> impl Future<Output = Result<Page<Record<T>>, Error>> + Send
    where
        C: Connection,
        T: Send,
        T::Id: Send,
        for<'t> Transaction<'t>: ReadOnlyRepository<T>,
    {
        self.connection.fetch_page(query)
    }
}

impl<C: Connection, E: CopyFrom> Handle<'_, C, E, AsRepository>
where
    for<'t> Transaction<'t>: Repository<E>,
{
    /// Adds a copy of `source` with the given options. Fails with [`Error::NotFound`] when the source
    /// does not exist, and otherwise as [`Repository::insert`] does.
    pub async fn copy(self, source: E::Id, options: E::Options) -> Result<Record<E>, Error> {
        let mut transaction = self.connection.begin().await?;
        let source = transaction.repository::<E>().fetch_by_id(source).await?;
        let new = E::copy_from(source, options);

        let copy = transaction.repository::<E>().insert(&new).await?;

        transaction.commit().await?;

        Ok(copy)
    }
}

impl<C: Repository<E>, E: Entity> Handle<'_, C, E, AsRepository> {
    /// See [`Repository::insert`].
    pub fn insert(self, new: &E::New) -> impl Future<Output = Result<Record<E>, Error>> + Send {
        self.connection.insert(new)
    }

    pub(crate) fn update(self, id: E::Id, row: Validated<E>) -> impl Future<Output = Result<Record<E>, Error>> + Send {
        self.connection.update(id, row)
    }

    /// See [`Repository::context`].
    pub fn context(self, id: Option<E::Id>, row: &E) -> impl Future<Output = Result<E::Context, Error>> + Send {
        self.connection.context(id, row)
    }

    /// See [`Repository::patch`].
    ///
    /// ```compile_fail
    /// use acebau_database::{Connection, Database, Entity, models::{ProductVersion, ProductVersionId}};
    /// async fn overwrite(db: &mut Database, id: ProductVersionId, row: ProductVersion) {
    ///     db.repository::<ProductVersion>().update(id, row.validate(&()).unwrap()).await.unwrap();
    /// }
    /// ```
    pub fn patch(self, id: E::Id, patch: E::Patch) -> impl Future<Output = Result<Record<E>, Error>> + Send
    where
        C: Connection,
        for<'t> Transaction<'t>: Repository<E>,
    {
        self.connection.patch(id, patch)
    }

    /// See [`Repository::delete`].
    pub fn delete(self, id: E::Id) -> impl Future<Output = Result<(), Error>> + Send {
        self.connection.delete(id)
    }

    /// See [`PreviewDeletion::deletion_impact`]. For files, read [`FileUse`](crate::views::FileUse) instead.
    ///
    /// ```compile_fail
    /// use acebau_database::{Connection, Database, models::{File, FileId}};
    /// async fn preview(db: &mut Database, id: FileId) {
    ///     db.repository::<File>().deletion_impact(id).await.unwrap();
    /// }
    /// ```
    pub fn deletion_impact(self, id: E::Id) -> impl Future<Output = Result<Vec<DeletionImpact>, Error>> + Send
    where
        C: Connection + PreviewDeletion<E>,
    {
        self.connection.deletion_impact(id)
    }

    /// See [`Replace::replace`].
    ///
    /// ```compile_fail
    /// use acebau_database::{Connection, Database, models::{File, FileId}};
    /// async fn substitute(db: &mut Database, a: FileId, b: FileId) {
    ///     db.repository::<File>().replace(a, b).await.unwrap();
    /// }
    /// ```
    pub fn replace(self, id: E::Id, replacement_id: E::Id) -> impl Future<Output = Result<(), Error>> + Send
    where
        C: Replace<E>,
    {
        self.connection.replace(id, replacement_id)
    }
}

impl<'a, 't, E: Entity> Handle<'a, Transaction<'t>, E, AsRepository>
where
    Transaction<'t>: Repository<E>,
{
    /// Locks the record until the transaction ends. Fails with [`Error::NotFound`] when it does not exist.
    pub async fn lock(self, id: E::Id) -> Result<Locked<'a, 't, E>, Error> {
        let row = Repository::<E>::lock(self.connection, id).await?;

        Ok(Locked {
            transaction: self.connection,
            id,
            row,
            parent: PhantomData,
        })
    }
}

impl<C, E> Handle<'_, C, Expanded<E>, AsRepository>
where
    C: Connection + Repository<E> + ReadOnlyRepository<Expanded<E>>,
    E: Expandable,
    for<'t> Transaction<'t>: Repository<E> + ReadOnlyRepository<Expanded<E>>,
{
    /// Stores a new entity as [`Repository::insert`] does, then reads it expanded.
    pub async fn insert(self, new: &E::New) -> Result<Record<Expanded<E>>, Error> {
        let mut transaction = self.connection.begin().await?;
        let id = transaction.repository::<E>().insert(new).await?.id;
        let record = transaction.repository::<E>().expand().fetch_by_id(id).await?;

        transaction.commit().await?;

        Ok(record)
    }

    /// Changes the entity `id` as [`Repository::patch`] does, then reads it expanded.
    pub async fn patch(self, id: E::Id, patch: E::Patch) -> Result<Record<Expanded<E>>, Error> {
        let mut transaction = self.connection.begin().await?;

        transaction.repository::<E>().patch(id, patch).await?;

        let record = transaction.repository::<E>().expand().fetch_by_id(id).await?;

        transaction.commit().await?;

        Ok(record)
    }
}

impl<C: View<T>, T> Handle<'_, C, T, AsView> {
    /// See [`View::find`].
    pub fn find(self, filter: C::Filter) -> impl Future<Output = Result<Vec<T>, Error>> + Send {
        self.connection.find(filter)
    }

    /// See [`View::fetch_all`].
    pub fn fetch_all(self) -> impl Future<Output = Result<Vec<T>, Error>> + Send {
        self.connection.fetch_all()
    }
}

impl<C: Connection + SummarizedView<T>, T> Handle<'_, C, T, AsView>
where
    for<'t> Transaction<'t>: SummarizedView<T, Filter = C::Filter, Summary = C::Summary>,
{
    /// All matching rows in their natural order and their summary from one snapshot.
    /// Fails with [`Error::IsolationLevel`] inside a transaction weaker than repeatable read.
    pub async fn find_with_summary(self, filter: C::Filter) -> Result<Selection<T, C::Summary>, Error> {
        let mut transaction = self.connection.begin_with(IsolationLevel::RepeatableRead).await?;
        let summary = transaction.summarize(&filter).await?;
        let rows = transaction.view::<T>().find(filter).await?;

        transaction.commit().await?;

        Ok(Selection { rows, summary })
    }
}

impl<C: Singleton<T>, T> Handle<'_, C, T, AsSingleton> {
    /// See [`Singleton::fetch`].
    pub fn fetch(self) -> impl Future<Output = Result<T, Error>> + Send {
        self.connection.fetch()
    }

    /// See [`Singleton::update`].
    pub fn update(self, patch: C::Patch) -> impl Future<Output = Result<T, Error>> + Send {
        self.connection.update(patch)
    }

    /// See [`Singleton::insert_if_new`].
    pub fn insert_if_new(self, value: &T) -> impl Future<Output = Result<(), Error>> + Send {
        self.connection.insert_if_new(value)
    }
}

/// A record locked in the caller's transaction, optionally under a parent of type `P`.
/// Writes use that transaction directly. To continue after a database error, begin a savepoint
/// before locking and roll it back on failure.
#[derive(Deref)]
pub struct Locked<'a, 't, E: Entity, P = ()> {
    transaction: &'a mut Transaction<'t>,
    id: E::Id,
    #[deref]
    row: E,
    parent: PhantomData<fn() -> P>,
}

impl<'a, 't, E: Entity> Locked<'a, 't, E> {
    /// Narrows the lock to a child of `parent_id`, or fails with [`Error::NotFound`] for another parent.
    pub(crate) fn under<P: Entity<Id: PartialEq>>(self, parent_id: P::Id) -> Result<Locked<'a, 't, E, P>, Error>
    where
        E: ChildOf<P>,
    {
        if self.row.parent_id() != Some(parent_id) {
            return Err(Error::NotFound);
        }

        Ok(Locked {
            transaction: self.transaction,
            id: self.id,
            row: self.row,
            parent: PhantomData,
        })
    }
}

impl<'t, E: Entity, P> Locked<'_, 't, E, P>
where
    Transaction<'t>: Repository<E>,
{
    /// Returns the entity and frees the transaction for other operations. The row stays locked.
    pub fn into_inner(self) -> E {
        self.row
    }

    /// Changes the locked record as [`Repository::patch`] does.
    pub async fn patch(mut self, patch: E::Patch) -> Result<Record<E>, Error> {
        self.row.try_apply(patch)?;

        let context = self
            .transaction
            .repository::<E>()
            .context(Some(self.id), &self.row)
            .await?;

        self.transaction
            .repository::<E>()
            .update(self.id, self.row.validate(&context)?)
            .await
    }

    /// Deletes the locked record as [`Repository::delete`] does.
    pub async fn delete(self) -> Result<(), Error> {
        self.transaction.repository::<E>().delete(self.id).await
    }
}

impl<E, P> Locked<'_, '_, E, P>
where
    E: ChildOf<P, Id: PartialEq>,
    P: Entity<Id: PartialEq>,
    for<'t> Transaction<'t>: Replace<E> + Repository<P>,
{
    /// Replaces the locked child with another child of the same parent as [`Child::replace`] does.
    ///
    /// ```compile_fail
    /// use acebau_database::{handle::Locked, models::{RecipeLine, RecipeLineId, ProductVariant}};
    /// async fn substitute(line: Locked<'_, '_, RecipeLine, ProductVariant>, b: RecipeLineId) {
    ///     line.replace(b).await.unwrap();
    /// }
    /// ```
    pub async fn replace(self, replacement_id: E::Id) -> Result<(), Error> {
        let parent_id = self.row.parent_id().ok_or(Error::NotFound)?;

        let found = self
            .transaction
            .repository::<E>()
            .child::<P>(parent_id)
            .lock(replacement_id);

        Replacement::check(self.id, replacement_id, found).await?;

        self.transaction
            .repository::<E>()
            .replace(self.id, replacement_id)
            .await
    }
}
