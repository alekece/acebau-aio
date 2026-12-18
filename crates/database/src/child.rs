use std::{collections::HashMap, future::Future, hash::Hash, num::NonZeroUsize};

use crate::{
    Connection, DeletionImpact, Entity, Error, Expandable, Expanded, Identity, IsolationLevel, ReadOnlyRepository,
    Record, ReplacementError, Repository, Transaction, Validated, replacement::Replacement,
};

/// A record addressed through [`Child`] when its identity must include its parent chain.
pub trait ChildOf: Identity<Id: Copy + Eq + Hash + Send + Sync> + Send + Sync {
    /// Identifiers from the outermost parent to the immediate parent.
    type Parent: Copy + Eq + Send + Sync + 'static;
    /// The flat repository's filter.
    type Filter: Default + Send;
    /// What creates this child apart from its parent.
    type Input: Clone + Send + Sync + 'static;
    /// The stored entity, without any expanded metadata.
    type Base: Entity;

    /// Selects the records of this parent in the flat repository.
    fn filter(parent: Self::Parent) -> Self::Filter;
    /// Supplies the owning parent to the flat create input. Fails when the child breaks a rule of that parent.
    fn new_in(parent: Self::Parent, input: &Self::Input) -> Result<<Self::Base as Entity>::New, Error>;
    /// Locks this parent chain until commit, or returns [`Error::NotFound`].
    fn lock_parent(
        parent: Self::Parent,
        transaction: &mut Transaction<'_>,
    ) -> impl Future<Output = Result<(), Error>> + Send;
    /// The parent chain of each existing record in `ids`, as seen by this transaction.
    fn parents(
        ids: &[Self::Id],
        transaction: &mut Transaction<'_>,
    ) -> impl Future<Output = Result<HashMap<Self::Id, Self::Parent>, Error>> + Send;
    /// Locks `id` for writing, or returns [`Error::NotFound`] if it does not belong to the already locked parent.
    fn lock_child(
        parent: Self::Parent,
        id: Self::Id,
        transaction: &mut Transaction<'_>,
    ) -> impl Future<Output = Result<(), Error>> + Send;
}

impl<E: ChildOf + Expandable> ChildOf for Expanded<E>
where
    E::Metadata: Send + Sync,
{
    type Parent = E::Parent;
    type Filter = E::Filter;
    type Input = E::Input;
    type Base = E::Base;

    fn filter(parent: Self::Parent) -> Self::Filter {
        E::filter(parent)
    }

    fn new_in(parent: Self::Parent, input: &Self::Input) -> Result<<Self::Base as Entity>::New, Error> {
        E::new_in(parent, input)
    }

    fn lock_parent(
        parent: Self::Parent,
        transaction: &mut Transaction<'_>,
    ) -> impl Future<Output = Result<(), Error>> + Send {
        E::lock_parent(parent, transaction)
    }

    fn lock_child(
        parent: Self::Parent,
        id: Self::Id,
        transaction: &mut Transaction<'_>,
    ) -> impl Future<Output = Result<(), Error>> + Send {
        E::lock_child(parent, id, transaction)
    }

    fn parents(
        ids: &[Self::Id],
        transaction: &mut Transaction<'_>,
    ) -> impl Future<Output = Result<HashMap<Self::Id, Self::Parent>, Error>> + Send {
        E::parents(ids, transaction)
    }
}

/// A record addressed by its parent chain and its own identifier.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Child<E: ChildOf>(pub E, E::Parent);

impl<E: ChildOf> Child<E> {
    /// A child addressed through `parent`.
    pub fn new(parent: E::Parent, entity: E) -> Self {
        Self(entity, parent)
    }
}

impl<E: ChildOf> Identity for Child<E> {
    type Id = (E::Parent, E::Id);
}

impl<P: Into<crate::FieldPatch<E, P>>, E: ChildOf + Entity<Patch = P>> From<P> for crate::FieldPatch<Child<E>, P> {
    fn from(input: P) -> Self {
        Self::new(input, |row, patch| Ok(Child(patch.into().on(row.0)?, row.1)))
    }
}

impl<E: ChildOf + Entity> Entity for Child<E>
where
    for<'t> Transaction<'t>: Repository<E>,
    <E::Base as Entity>::New: crate::NewEntity<E>,
{
    const TABLE: &'static str = E::TABLE;
    type Patch = E::Patch;
    type Context = E::Context;
    type New = (E::Parent, E::Input);

    fn validate(self, context: &Self::Context) -> Result<Validated<Self>, Error> {
        <E as Entity>::validate(self.0, context).map(|entity| Validated::new(Self(entity.into_inner(), self.1)))
    }
}

impl<E: ChildOf> Child<E> {
    fn under(parent: E::Parent, record: Record<E>) -> Record<Self> {
        Record {
            id: (parent, record.id),
            data: Self(record.data, parent),
        }
    }

    /// Confirms the child belongs to the given parent chain.
    async fn ensure_parent(parent: E::Parent, id: E::Id, transaction: &mut Transaction<'_>) -> Result<(), Error> {
        if E::parents(&[id], transaction).await?.get(&id) != Some(&parent) {
            return Err(Error::NotFound);
        }
        Ok(())
    }

    async fn records(rows: Vec<Record<E>>, transaction: &mut Transaction<'_>) -> Result<Vec<Record<Self>>, Error>
    where
        E::Id: Copy,
    {
        let ids: Vec<_> = rows.iter().map(|record| record.id).collect();
        let parents = E::parents(&ids, transaction).await?;
        rows.into_iter()
            .map(|row| {
                let parent = parents.get(&row.id).copied().ok_or(Error::NotFound)?;
                Ok(Self::under(parent, row))
            })
            .collect()
    }
}

impl<E: ChildOf> Record<Child<E>> {
    fn flat(self) -> Record<E> {
        Record {
            id: self.id.1,
            data: self.data.0,
        }
    }
}

impl<C: Connection, E: ChildOf> ReadOnlyRepository<Child<E>> for C
where
    E::Id: Copy + Eq + Send + Sync,
    for<'t> Transaction<'t>: ReadOnlyRepository<E, Filter = E::Filter>,
{
    type Filter = Option<E::Parent>;

    async fn find(&mut self, parent: Self::Filter) -> Result<Vec<Record<Child<E>>>, Error> {
        let mut transaction = self.begin_with(IsolationLevel::RepeatableRead).await?;
        let children = if let Some(parent) = parent {
            transaction
                .repository::<E>()
                .find(E::filter(parent))
                .await?
                .into_iter()
                .map(|record| Child::under(parent, record))
                .collect()
        } else {
            let rows = transaction.repository::<E>().fetch_all().await?;
            Child::records(rows, &mut transaction).await?
        };
        transaction.commit().await?;
        Ok(children)
    }

    async fn fetch_by_id(&mut self, (parent, id): (E::Parent, E::Id)) -> Result<Record<Child<E>>, Error> {
        let mut transaction = self.begin_with(IsolationLevel::RepeatableRead).await?;
        Child::<E>::ensure_parent(parent, id, &mut transaction).await?;
        let row = transaction.repository::<E>().fetch_by_id(id).await?;
        transaction.commit().await?;
        Ok(Child::under(parent, row))
    }

    async fn fetch_many(&mut self, ids: &[(E::Parent, E::Id)]) -> Result<Vec<Record<Child<E>>>, Error> {
        let mut transaction = self.begin_with(IsolationLevel::RepeatableRead).await?;
        let own_ids: Vec<_> = ids.iter().map(|(_, id)| *id).collect();
        let rows = transaction.repository::<E>().fetch_many(&own_ids).await?;
        let mut records = Child::records(rows, &mut transaction).await?;
        records.retain(|record| ids.contains(&record.id));
        transaction.commit().await?;
        Ok(records)
    }

    async fn count(&mut self) -> Result<usize, Error> {
        let mut transaction = self.begin().await?;
        let count = transaction.repository::<E>().count().await?;
        transaction.commit().await?;
        Ok(count)
    }

    async fn fetch_scan(&mut self, offset: usize, size: NonZeroUsize) -> Result<Vec<Record<Child<E>>>, Error> {
        let mut transaction = self.begin_with(IsolationLevel::RepeatableRead).await?;
        let rows = transaction.repository::<E>().fetch_scan(offset, size).await?;
        let records = Child::records(rows, &mut transaction).await?;
        transaction.commit().await?;
        Ok(records)
    }
}

impl<E: ChildOf + Entity> crate::NewEntity<Child<E>> for Validated<Child<E>>
where
    for<'t> Transaction<'t>: Repository<E>,
    <E::Base as Entity>::New: crate::NewEntity<E>,
{
    fn insert_into<C: Repository<Child<E>>>(
        &self,
        connection: &mut C,
    ) -> impl Future<Output = Result<Record<Child<E>>, Error>> + Send {
        Repository::<Child<E>>::insert(connection, self.clone())
    }
}

impl<E: ChildOf + Entity> crate::NewEntity<Child<E>> for (E::Parent, E::Input)
where
    for<'t> Transaction<'t>: Repository<E>,
    <E::Base as Entity>::New: crate::NewEntity<E>,
{
    async fn insert_into<C: Repository<Child<E>>>(&self, connection: &mut C) -> Result<Record<Child<E>>, Error> {
        let (parent, input) = self;
        let mut transaction = connection.begin().await?;
        E::lock_parent(*parent, &mut transaction).await?;
        let new = E::new_in(*parent, input)?;
        let record = transaction.repository::<E>().insert(&new).await?;
        Child::<E>::ensure_parent(*parent, record.id, &mut transaction).await?;
        transaction.commit().await?;
        Ok(Child::under(*parent, record))
    }
}

impl<C: Connection, E: ChildOf + Entity> crate::repository::RowLock<Child<E>> for C
where
    for<'t> Transaction<'t>: Repository<E>,
{
    async fn lock_row(&mut self, (parent, id): (E::Parent, E::Id)) -> Result<Child<E>, Error> {
        let mut transaction = self.begin().await?;
        E::lock_parent(parent, &mut transaction).await?;
        E::lock_child(parent, id, &mut transaction).await?;
        let stored = Repository::<E>::lock(&mut transaction, id).await?;
        transaction.commit().await?;
        Ok(Child(stored, parent))
    }
}

impl<C: Connection, E: ChildOf + Entity> Repository<Child<E>> for C
where
    E::Id: Copy + Eq + Send + Sync,
    E::Patch: Send,
    E::New: Send + Sync,
    for<'t> Transaction<'t>: Repository<E> + ReadOnlyRepository<E, Filter = E::Filter>,
    <E::Base as Entity>::New: crate::NewEntity<E>,
{
    async fn patch(&mut self, (parent, id): (E::Parent, E::Id), patch: E::Patch) -> Result<Record<Child<E>>, Error> {
        let mut transaction = self.begin().await?;
        E::lock_parent(parent, &mut transaction).await?;
        E::lock_child(parent, id, &mut transaction).await?;
        let record = transaction.repository::<E>().patch(id, patch).await?;
        transaction.commit().await?;
        Ok(Child::under(parent, record))
    }

    async fn context(&mut self, row: &Child<E>, stored: Option<&Record<Child<E>>>) -> Result<E::Context, Error> {
        let mut transaction = self.begin().await?;
        let stored = stored.map(|record| Record {
            id: record.id.1,
            data: record.data.0.clone(),
        });
        let context = Repository::<E>::context(&mut transaction, &row.0, stored.as_ref()).await?;
        transaction.commit().await?;
        Ok(context)
    }

    async fn insert(&mut self, row: Validated<Child<E>>) -> Result<Record<Child<E>>, Error> {
        let Child(entity, parent) = row.into_inner();
        let mut transaction = self.begin().await?;
        E::lock_parent(parent, &mut transaction).await?;
        let row = Repository::<E>::validate_row(&mut transaction, entity, None).await?;
        let record = Repository::<E>::insert(&mut transaction, row).await?;
        Child::<E>::ensure_parent(parent, record.id, &mut transaction).await?;
        transaction.commit().await?;
        Ok(Child::under(parent, record))
    }

    async fn update(
        &mut self,
        (parent, id): (E::Parent, E::Id),
        row: Validated<Child<E>>,
    ) -> Result<Record<Child<E>>, Error> {
        let Child(entity, owner) = row.into_inner();
        if owner != parent {
            return Err(Error::NotFound);
        }
        let mut transaction = self.begin().await?;
        E::lock_parent(parent, &mut transaction).await?;
        E::lock_child(parent, id, &mut transaction).await?;
        let stored = transaction.repository::<E>().fetch_by_id(id).await?;
        let row = Repository::<E>::validate_row(&mut transaction, entity, Some(&stored)).await?;
        let record = Repository::<E>::update(&mut transaction, id, row).await?;
        Child::<E>::ensure_parent(parent, record.id, &mut transaction).await?;
        transaction.commit().await?;
        Ok(Child::under(parent, record))
    }

    async fn delete(&mut self, (parent, id): (E::Parent, E::Id)) -> Result<(), Error> {
        let mut transaction = self.begin().await?;
        E::lock_parent(parent, &mut transaction).await?;
        E::lock_child(parent, id, &mut transaction).await?;
        transaction.repository::<E>().delete(id).await?;
        transaction.commit().await
    }

    async fn deletion_impact(&mut self, (parent, id): (E::Parent, E::Id)) -> Result<Vec<DeletionImpact>, Error> {
        let mut transaction = self.begin_with(IsolationLevel::RepeatableRead).await?;
        Child::<E>::ensure_parent(parent, id, &mut transaction).await?;
        let impact = transaction.repository::<E>().deletion_impact(id).await?;
        transaction.commit().await?;
        Ok(impact)
    }

    async fn replace(
        &mut self,
        (parent, id): (E::Parent, E::Id),
        (other, replacement): (E::Parent, E::Id),
    ) -> Result<(), Error> {
        let mut transaction = self.begin().await?;
        E::lock_parent(parent, &mut transaction).await?;
        E::lock_child(parent, id, &mut transaction).await?;
        if other != parent {
            return Err(ReplacementError::Unknown.into());
        }
        Replacement::check(id, replacement, E::lock_child(parent, replacement, &mut transaction)).await?;
        transaction.repository::<E>().replace(id, replacement).await?;
        transaction.commit().await
    }
}

/// The repository of the children of one parent.
pub struct Children<'a, C, E: ChildOf> {
    pub(crate) connection: &'a mut C,
    pub(crate) parent: E::Parent,
}

impl<'a, C, E: ChildOf + Expandable> Children<'a, C, E> {
    /// The same parent's children with their metadata.
    pub fn expand(self) -> Children<'a, C, Expanded<E>> {
        Children {
            connection: self.connection,
            parent: self.parent,
        }
    }
}

impl<C: ReadOnlyRepository<Child<E>, Filter = Option<E::Parent>>, E: ChildOf> Children<'_, C, E> {
    pub async fn find(&mut self) -> Result<Vec<Record<E>>, Error> {
        Ok(self
            .connection
            .find(Some(self.parent))
            .await?
            .into_iter()
            .map(Record::flat)
            .collect())
    }

    pub async fn fetch_by_id(&mut self, id: E::Id) -> Result<Record<E>, Error> {
        Ok(self.connection.fetch_by_id((self.parent, id)).await?.flat())
    }
}

impl<C: Connection + Repository<Child<E>>, E: Entity + ChildOf> Children<'_, C, E>
where
    E::Id: Copy + Eq + Send,
    for<'t> Transaction<'t>: Repository<Child<E>> + Repository<E>,
    <E::Base as Entity>::New: crate::NewEntity<E>,
{
    pub async fn insert(&mut self, new: &E::Input) -> Result<Record<E>, Error> {
        Ok(self
            .connection
            .repository::<Child<E>>()
            .insert(&(self.parent, new.clone()))
            .await?
            .flat())
    }

    pub async fn update(&mut self, id: E::Id, row: Validated<E>) -> Result<Record<E>, Error> {
        let child = Validated::new(Child(row.into_inner(), self.parent));
        Ok(self
            .connection
            .repository::<Child<E>>()
            .update((self.parent, id), child)
            .await?
            .flat())
    }

    pub async fn patch(&mut self, id: E::Id, patch: E::Patch) -> Result<Record<E>, Error> {
        Ok(self
            .connection
            .repository::<Child<E>>()
            .patch((self.parent, id), patch)
            .await?
            .flat())
    }

    pub async fn delete(&mut self, id: E::Id) -> Result<(), Error> {
        self.connection.delete((self.parent, id)).await
    }

    pub async fn deletion_impact(&mut self, id: E::Id) -> Result<Vec<DeletionImpact>, Error> {
        self.connection.deletion_impact((self.parent, id)).await
    }

    pub async fn replace(&mut self, id: E::Id, replacement: E::Id) -> Result<(), Error> {
        self.connection
            .replace((self.parent, id), (self.parent, replacement))
            .await
    }
}

#[cfg(test)]
mod tests {
    use sqlx::PgPool;

    use super::*;
    use crate::{
        Database,
        models::{NewReferentialEntry, Referential, ReferentialEntry, ReferentialEntryPatch},
        testing::{name, referential},
    };

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn both_child_handles_use_the_same_owner_and_transaction(pool: PgPool) {
        let mut db = Database::from(pool);
        let first = db
            .repository::<Referential>()
            .insert(&referential("Colour"))
            .await
            .unwrap()
            .id;
        let other = db
            .repository::<Referential>()
            .insert(&referential("Finish"))
            .await
            .unwrap()
            .id;
        let mut transaction = db.begin_with(IsolationLevel::RepeatableRead).await.unwrap();
        let new = NewReferentialEntry {
            name: name("Red"),
            code: None,
            shade: None,
        };
        let child = transaction
            .repository::<Child<ReferentialEntry>>()
            .insert(&(first, new))
            .await
            .unwrap();
        let (_, id) = child.id;
        let expanded = transaction
            .repository::<Expanded<ReferentialEntry>>()
            .child(first)
            .fetch_by_id(id)
            .await
            .unwrap();
        assert_eq!(expanded.entity, child.data.0);
        assert!(matches!(
            transaction
                .repository::<Child<ReferentialEntry>>()
                .patch((other, id), ReferentialEntryPatch::default())
                .await,
            Err(Error::NotFound)
        ));
        let requested = [(other, id), (first, id), (first, id)];
        assert_eq!(
            transaction
                .repository::<Child<ReferentialEntry>>()
                .fetch_many(&requested)
                .await
                .unwrap(),
            [child]
        );
        transaction.rollback().await.unwrap();
        assert!(matches!(
            db.repository::<ReferentialEntry>().fetch_by_id(id).await,
            Err(Error::NotFound)
        ));
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn a_scoped_list_sees_uncommitted_children_in_its_snapshot(pool: PgPool) {
        let mut db = Database::from(pool);
        let parent = db
            .repository::<Referential>()
            .insert(&referential("Finish"))
            .await
            .unwrap()
            .id;
        let mut transaction = db.begin_with(IsolationLevel::RepeatableRead).await.unwrap();
        let child = transaction
            .repository::<ReferentialEntry>()
            .child(parent)
            .insert(&NewReferentialEntry {
                name: name("Matte"),
                code: None,
                shade: None,
            })
            .await
            .unwrap();

        assert_eq!(
            transaction
                .repository::<ReferentialEntry>()
                .child(parent)
                .find()
                .await
                .unwrap(),
            [child]
        );
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn child_impact_requires_a_repeatable_snapshot(pool: PgPool) {
        let mut db = Database::from(pool);
        let parent = db
            .repository::<Referential>()
            .insert(&referential("Finish"))
            .await
            .unwrap()
            .id;
        let id = db
            .repository::<ReferentialEntry>()
            .child(parent)
            .insert(&NewReferentialEntry {
                name: name("Matte"),
                code: None,
                shade: None,
            })
            .await
            .unwrap()
            .id;
        let mut transaction = db.begin().await.unwrap();
        assert!(matches!(
            transaction
                .repository::<ReferentialEntry>()
                .child(parent)
                .deletion_impact(id)
                .await,
            Err(Error::IsolationLevel { .. })
        ));
        transaction.rollback().await.unwrap();
        assert!(
            db.repository::<Child<ReferentialEntry>>()
                .deletion_impact((parent, id))
                .await
                .unwrap()
                .is_empty()
        );
    }
}
