//! A connection narrowed to the values of one type, and the kinds of access it gives to them.

use std::{future::Future, marker::PhantomData, num::NonZeroUsize};

use derive_more::{Deref, DerefMut};

use crate::{
    Connection, DeletionImpact, Entity, Error, Expandable, Expanded, Identity, Page, PageQuery, ReadOnlyRepository,
    Record, Repository, Singleton, Transaction, View,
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

impl<'a, C, T: crate::ChildOf> Handle<'a, C, T, AsRepository> {
    /// Narrows access to children of `parent`, including every identifier in its chain.
    pub fn child(self, parent: T::Parent) -> crate::Children<'a, C, T> {
        crate::Children {
            connection: self.connection,
            parent,
        }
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
    pub fn fetch_by_id(self, id: T::Id) -> impl Future<Output = Result<Record<T>, Error>> + Send {
        self.connection.fetch_by_id(id)
    }

    /// See [`ReadOnlyRepository::ensure_exists`].
    pub fn ensure_exists(self, id: T::Id) -> impl Future<Output = Result<(), Error>> + Send
    where
        C: Send,
        T::Id: Send,
    {
        self.connection.ensure_exists(id)
    }

    /// See [`ReadOnlyRepository::fetch_many`].
    pub fn fetch_many(self, ids: &[T::Id]) -> impl Future<Output = Result<Vec<Record<T>>, Error>> + Send {
        self.connection.fetch_many(ids)
    }

    /// See [`ReadOnlyRepository::count`].
    pub fn count(self) -> impl Future<Output = Result<usize, Error>> + Send {
        self.connection.count()
    }

    /// See [`ReadOnlyRepository::fetch_scan`].
    pub fn fetch_scan(
        self,
        offset: usize,
        size: NonZeroUsize,
    ) -> impl Future<Output = Result<Vec<Record<T>>, Error>> + Send {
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

impl<C: Repository<E>, E: Entity> Handle<'_, C, E, AsRepository> {
    /// Inserts a validated entity or the records described by its creation input.
    pub fn insert<N: crate::NewEntity<E>>(self, new: &N) -> impl Future<Output = Result<Record<E>, Error>> + Send {
        new.insert_into(self.connection)
    }

    /// See [`Repository::update`].
    pub async fn update(self, id: E::Id, row: crate::Validated<E>) -> Result<Record<E>, Error> {
        Ok(self.connection.update(id, row).await?.0)
    }

    /// See [`Repository::patch`].
    pub async fn patch(self, id: E::Id, patch: E::Patch) -> Result<Record<E>, Error>
    where
        for<'t> Transaction<'t>: Repository<E>,
    {
        Ok(self.connection.patch(id, patch).await?.0)
    }

    /// See [`Repository::delete`].
    pub fn delete(self, id: E::Id) -> impl Future<Output = Result<(), Error>> + Send {
        self.connection.delete(id)
    }

    /// See [`Repository::deletion_impact`].
    pub fn deletion_impact(self, id: E::Id) -> impl Future<Output = Result<Vec<DeletionImpact>, Error>> + Send
    where
        C: Send,
        E::Id: Send,
    {
        self.connection.deletion_impact(id)
    }

    /// See [`Repository::replace`].
    pub fn replace(self, id: E::Id, replacement_id: E::Id) -> impl Future<Output = Result<(), Error>> + Send
    where
        C: Connection,
        E::Id: Copy + PartialEq + Send,
        for<'t> Transaction<'t>: Repository<E>,
    {
        self.connection.replace(id, replacement_id)
    }

    /// See [`Repository::insert_then_expand`].
    pub fn insert_then_expand(self, new: &E::New) -> impl Future<Output = Result<Record<Expanded<E>>, Error>> + Send
    where
        C: Connection,
        E: Expandable + Send,
        E::New: Sync,
        E::Id: Send,
        E::Metadata: Send,
        for<'t> Transaction<'t>: Repository<E> + ReadOnlyRepository<Expanded<E>>,
    {
        self.connection.insert_then_expand(new)
    }

    /// See [`Repository::patch_then_expand`].
    pub fn patch_then_expand(
        self,
        id: E::Id,
        patch: E::Patch,
    ) -> impl Future<Output = Result<Record<Expanded<E>>, Error>> + Send
    where
        C: Connection,
        E: Expandable + Send,
        E::Id: Clone + Send,
        E::Patch: Send,
        E::Metadata: Send,
        for<'t> Transaction<'t>: Repository<E> + ReadOnlyRepository<Expanded<E>>,
    {
        self.connection.patch_then_expand(id, patch)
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
