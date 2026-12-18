use std::future::Future;

use sqlx::{
    FromRow, Postgres,
    postgres::{PgArguments, PgRow},
    query::QueryScalar,
};

use crate::{
    Connection, DeletionImpact, Entity, Error, Executor, Expandable, Expanded, Identity, Record, ReplacementError,
    Transaction,
};

/// A record addressed within the chain of its parents.
pub trait Child: Identity {
    /// The identifiers from the outermost parent to the immediate parent.
    type Parent: Copy + Send;
}

impl<E: Child + Expandable> Child for Expanded<E> {
    type Parent = E::Parent;
}

/// Access to the children of one parent chain.
pub struct Scoped<'a, C, E: Child> {
    pub(crate) connection: &'a mut C,
    pub(crate) parent: E::Parent,
}

/// Reads and writes within one parent chain. A child of another parent is not found.
pub trait ChildRepository<E: Entity + Child>: Send {
    /// What creates a child, apart from its parent.
    type New;

    /// The children of this parent in their natural order.
    fn find(&mut self) -> impl Future<Output = Result<Vec<Record<E>>, Error>> + Send;

    /// The child `id`, or [`Error::NotFound`] if this parent has no such child.
    fn fetch_by_id(&mut self, id: E::Id) -> impl Future<Output = Result<Record<E>, Error>> + Send;

    /// Adds a child or returns [`Error::NotFound`] if the parent chain does not exist.
    fn insert(&mut self, new: &Self::New) -> impl Future<Output = Result<Record<E>, Error>> + Send;

    /// Applies `patch` to the child `id`, or returns [`Error::NotFound`] if it does not belong to this parent.
    fn update(&mut self, id: E::Id, patch: E::Patch) -> impl Future<Output = Result<Record<E>, Error>> + Send;

    /// Deletes the child `id`, or returns [`Error::NotFound`] if it does not belong to this parent.
    fn delete(&mut self, id: E::Id) -> impl Future<Output = Result<(), Error>> + Send;

    /// What deleting the child `id` touches. Fails as [`Self::fetch_by_id`] does.
    fn deletion_impact(&mut self, id: E::Id) -> impl Future<Output = Result<Vec<DeletionImpact>, Error>> + Send
    where
        E::Id: Send,
    {
        async move {
            self.fetch_by_id(id).await?;
            Ok(Vec::new())
        }
    }

    /// Replaces the child `id` with another child of the same parent, then deletes it atomically.
    /// Fails as [`Self::delete`] does, or with [`Error::Replacement`] for an unsuitable replacement.
    fn replace(&mut self, id: E::Id, replacement_id: E::Id) -> impl Future<Output = Result<(), Error>> + Send;
}

impl<C: Connection, E: Child + Entity> Scoped<'_, C, E>
where
    E::Id: Copy + PartialEq + Send + Unpin,
    for<'r> (E::Id,): FromRow<'r, PgRow>,
    for<'a, 'b> Scoped<'a, Transaction<'b>, E>: ChildRepository<E>,
{
    /// Replaces an unreferenced child. `lock_pair` locks the matching children in identifier order.
    pub(crate) async fn replace_unreferenced(
        &mut self,
        id: E::Id,
        replacement_id: E::Id,
        lock_pair: QueryScalar<'_, Postgres, E::Id, PgArguments>,
    ) -> Result<(), Error> {
        let mut transaction = self.connection.begin().await?;
        let pair = lock_pair.fetch_all(transaction.executor()).await?;

        if !pair.contains(&id) {
            return Err(Error::NotFound);
        }
        if id == replacement_id || !pair.contains(&replacement_id) {
            return Err(ReplacementError::Unknown.into());
        }

        transaction.repository::<E>().of(self.parent).delete(id).await?;
        transaction.commit().await
    }
}
