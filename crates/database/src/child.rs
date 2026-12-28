use std::marker::PhantomData;

use crate::{
    Connection, DeletionImpact, Entity, Error, Expandable, Expanded, IsolationLevel, ReadOnlyRepository, Record,
    Repository, Transaction, replacement::Replacement,
};

/// An entity stored under a record of the entity `P`, its parent, which it names.
pub trait ChildOf<P: Entity>: Entity {
    /// The column of its table holding its parent's identifier.
    const PARENT_KEY: &'static str;

    /// The identifier of its parent; none when it is stored under a record of another entity.
    fn parent_id(&self) -> Option<P::Id>;
}

/// The children of type `E` of one parent of type `P`, read as `T`: entities, or entities expanded with what is read beside them.
/// Each operation fails with [`Error::NotFound`] when the parent does not exist or has no such child.
pub struct Child<'a, C, E: ChildOf<P>, P: Entity, T = E> {
    connection: &'a mut C,
    parent_id: P::Id,
    access: PhantomData<fn() -> (E, T)>,
}

impl<'a, C, E: ChildOf<P>, P: Entity> Child<'a, C, E, P> {
    /// The children of `connection` under the parent `parent_id`.
    pub(crate) fn new(connection: &'a mut C, parent_id: P::Id) -> Self {
        Self {
            connection,
            parent_id,
            access: PhantomData,
        }
    }

    /// These children, read expanded.
    pub fn expand(self) -> Child<'a, C, E, P, Expanded<E>>
    where
        E: Expandable,
    {
        Child {
            connection: self.connection,
            parent_id: self.parent_id,
            access: PhantomData,
        }
    }
}

impl<C, E, P> Child<'_, C, E, P>
where
    C: Connection + Repository<E> + Repository<P>,
    E: ChildOf<P>,
    P: Entity<Id: PartialEq>,
    for<'t> Transaction<'t>: Repository<E> + Repository<P>,
{
    /// The child `id`, as [`ReadOnlyRepository::fetch_by_id`] reads it.
    pub async fn fetch_by_id(self, id: E::Id) -> Result<Record<E>, Error> {
        let record = ReadOnlyRepository::<E>::fetch_by_id(self.connection, id).await?;

        if record.parent_id() != Some(self.parent_id) {
            return Err(Error::NotFound);
        }

        Ok(record)
    }

    /// Locks the parent, then the child `id`, until the transaction ends.
    pub async fn lock(self, id: E::Id) -> Result<E, Error> {
        self.connection.repository::<P>().lock(self.parent_id).await?;

        let child = self.connection.repository::<E>().lock(id).await?;

        if child.parent_id() != Some(self.parent_id) {
            return Err(Error::NotFound);
        }

        Ok(child)
    }

    /// Changes the child `id` as [`Repository::patch`] does.
    pub async fn patch(self, id: E::Id, patch: E::Patch) -> Result<Record<E>, Error> {
        let mut transaction = self.connection.begin().await?;

        let child = transaction
            .repository::<E>()
            .child::<P>(self.parent_id)
            .lock(id)
            .await?;

        let record = transaction.patch_locked(id, child, patch).await?;

        transaction.commit().await?;

        Ok(record)
    }

    /// Deletes the child `id` as [`Repository::delete`] does.
    pub async fn delete(self, id: E::Id) -> Result<(), Error> {
        let mut transaction = self.connection.begin().await?;

        transaction
            .repository::<E>()
            .child::<P>(self.parent_id)
            .lock(id)
            .await?;
        transaction.repository::<E>().delete(id).await?;
        transaction.commit().await
    }

    /// What deleting the child `id` deletes with it, as [`Repository::deletion_impact`] lists it.
    pub async fn deletion_impact(self, id: E::Id) -> Result<Vec<DeletionImpact>, Error> {
        let mut transaction = self.connection.begin_with(IsolationLevel::RepeatableRead).await?;

        transaction
            .repository::<E>()
            .child::<P>(self.parent_id)
            .fetch_by_id(id)
            .await?;

        let impact = transaction.repository::<E>().deletion_impact(id).await?;

        transaction.commit().await?;

        Ok(impact)
    }

    /// Replaces the child `id` with another child of the parent, then deletes it, as [`Repository::replace`] does;
    /// the replacement stays locked until the transaction ends. Fails with
    /// [`ReplacementError::Unknown`](crate::ReplacementError::Unknown) when the replacement is no other child of the
    /// parent.
    pub async fn replace(self, id: E::Id, replacement_id: E::Id) -> Result<(), Error>
    where
        E::Id: PartialEq,
    {
        let mut transaction = self.connection.begin().await?;

        transaction
            .repository::<E>()
            .child::<P>(self.parent_id)
            .lock(id)
            .await?;

        let found = transaction
            .repository::<E>()
            .child::<P>(self.parent_id)
            .lock(replacement_id);

        Replacement::check(id, replacement_id, found).await?;

        transaction.repository::<E>().replace(id, replacement_id).await?;
        transaction.commit().await
    }
}

impl<C, E, P> Child<'_, C, E, P, Expanded<E>>
where
    C: Connection + Repository<E> + Repository<P> + ReadOnlyRepository<Expanded<E>>,
    E: ChildOf<P> + Expandable,
    P: Entity<Id: PartialEq>,
    for<'t> Transaction<'t>: Repository<E> + Repository<P> + ReadOnlyRepository<Expanded<E>>,
{
    /// The child `id`, expanded.
    pub async fn fetch_by_id(self, id: E::Id) -> Result<Record<Expanded<E>>, Error> {
        let record = ReadOnlyRepository::<Expanded<E>>::fetch_by_id(self.connection, id).await?;

        if record.entity.parent_id() != Some(self.parent_id) {
            return Err(Error::NotFound);
        }

        Ok(record)
    }

    /// Changes the child `id` as [`Child::patch`] does, then reads it expanded.
    pub async fn patch(self, id: E::Id, patch: E::Patch) -> Result<Record<Expanded<E>>, Error> {
        let mut transaction = self.connection.begin().await?;

        transaction
            .repository::<E>()
            .child::<P>(self.parent_id)
            .patch(id, patch)
            .await?;

        let record = transaction.repository::<E>().expand().fetch_by_id(id).await?;

        transaction.commit().await?;

        Ok(record)
    }
}
