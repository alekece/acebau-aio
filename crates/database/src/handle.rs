//! A connection narrowed to the values of one type, and the kinds of access it gives to them.

use std::{future::Future, marker::PhantomData, num::NonZeroUsize};

use crate::{
    Connection, Entity, Error, Expandable, Expanded, Identity, Page, PageQuery, ReadOnlyRepository, Record, Transaction,
};

/// Access to the values of type `T` through their repository: read them, and write them when they are entities.
pub enum Repository {}

/// Access to the values of type `T` through their view.
pub enum View {}

/// Access to the value of type `T` stored at most once.
pub enum Singleton {}

/// A connection narrowed to the values of type `T`, with the access `K` gives to them: [`Repository`], [`View`] or
/// [`Singleton`].
pub struct Handle<'a, C, T, K> {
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

impl<C: ReadOnlyRepository<T>, T: Identity> Handle<'_, C, T, Repository> {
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

impl<C: crate::Repository<E>, E: Entity> Handle<'_, C, E, Repository> {
    /// See [`crate::Repository::insert`].
    pub fn insert(self, new: &E::New) -> impl Future<Output = Result<Record<E>, Error>> + Send {
        self.connection.insert(new)
    }

    /// See [`crate::Repository::update`].
    pub fn update(self, id: E::Id, patch: E::Patch) -> impl Future<Output = Result<Record<E>, Error>> + Send {
        self.connection.update(id, patch)
    }

    /// See [`crate::Repository::delete`].
    pub fn delete(self, id: E::Id) -> impl Future<Output = Result<(), Error>> + Send {
        self.connection.delete(id)
    }

    /// See [`crate::Repository::insert_then_expand`].
    pub fn insert_then_expand(self, new: &E::New) -> impl Future<Output = Result<Record<Expanded<E>>, Error>> + Send
    where
        C: Connection,
        E: Expandable + Send,
        E::New: Sync,
        E::Id: Send,
        E::Metadata: Send,
        for<'t> Transaction<'t>: crate::Repository<E> + ReadOnlyRepository<Expanded<E>>,
    {
        self.connection.insert_then_expand(new)
    }

    /// See [`crate::Repository::update_then_expand`].
    pub fn update_then_expand(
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
        for<'t> Transaction<'t>: crate::Repository<E> + ReadOnlyRepository<Expanded<E>>,
    {
        self.connection.update_then_expand(id, patch)
    }
}

impl<C: crate::View<T>, T> Handle<'_, C, T, View> {
    /// See [`crate::View::find`].
    pub fn find(self, filter: C::Filter) -> impl Future<Output = Result<Vec<T>, Error>> + Send {
        self.connection.find(filter)
    }

    /// See [`crate::View::fetch_all`].
    pub fn fetch_all(self) -> impl Future<Output = Result<Vec<T>, Error>> + Send {
        self.connection.fetch_all()
    }
}

impl<C: crate::Singleton<T>, T> Handle<'_, C, T, Singleton> {
    /// See [`crate::Singleton::fetch`].
    pub fn fetch(self) -> impl Future<Output = Result<T, Error>> + Send {
        self.connection.fetch()
    }

    /// See [`crate::Singleton::update`].
    pub fn update(self, patch: C::Patch) -> impl Future<Output = Result<T, Error>> + Send {
        self.connection.update(patch)
    }

    /// See [`crate::Singleton::insert_if_new`].
    pub fn insert_if_new(self, value: &T) -> impl Future<Output = Result<(), Error>> + Send {
        self.connection.insert_if_new(value)
    }
}
