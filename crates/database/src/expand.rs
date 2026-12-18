use sqlx::{FromRow, postgres::PgRow};

use crate::{
    Connection, DeletionImpact, Entity, Error, Identity, NewEntity, ReadOnlyRepository, Record, Repository,
    Transaction, Validated, repository::RowLock,
};

/// An entity read with metadata beside it.
pub trait Expandable: Entity {
    /// What is read beside the entity.
    type Metadata: Clone + Send + Sync + 'static;
}

/// An entity with its metadata, read beside it. It has the entity's identity.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Expanded<E: Expandable> {
    pub entity: E,
    pub metadata: E::Metadata,
}

impl<E: Expandable> Identity for Expanded<E> {
    type Id = E::Id;
}

impl<P: Into<crate::FieldPatch<E, P>>, E: Expandable<Patch = P>> From<P> for crate::FieldPatch<Expanded<E>, P> {
    fn from(input: P) -> Self {
        Self::new(input, |row, patch| {
            Ok(Expanded {
                entity: patch.into().on(row.entity)?,
                metadata: row.metadata,
            })
        })
    }
}

impl<E: Expandable + for<'r> FromRow<'r, PgRow>> NewEntity<E> for Validated<Expanded<E>> {
    fn insert_into<C: Repository<E>>(
        &self,
        connection: &mut C,
    ) -> impl Future<Output = Result<Record<E>, Error>> + Send {
        Repository::<E>::insert(connection, Validated::new(self.entity.clone()))
    }
}

impl<E: Expandable> Entity for Expanded<E>
where
    for<'t> Transaction<'t>: Repository<E> + ReadOnlyRepository<Expanded<E>>,
{
    const TABLE: &'static str = E::TABLE;
    type Patch = E::Patch;
    type Context = E::Context;
    type New = E::New;
    fn validate(self, context: &Self::Context) -> Result<Validated<Self>, Error> {
        let entity = self.entity.validate(context)?.into_inner();
        Ok(Validated::new(Self {
            entity,
            metadata: self.metadata,
        }))
    }
}

impl<E: Expandable, N: NewEntity<E>> NewEntity<Expanded<E>> for N
where
    for<'t> Transaction<'t>: Repository<E> + ReadOnlyRepository<Expanded<E>>,
{
    async fn insert_into<C: Repository<Expanded<E>>>(&self, connection: &mut C) -> Result<Record<Expanded<E>>, Error> {
        let mut transaction = connection.begin().await?;
        let id = self.insert_into(&mut transaction).await?.id;
        let record = transaction.repository::<Expanded<E>>().fetch_by_id(id).await?;
        transaction.commit().await?;
        Ok(record)
    }
}

impl<C: Connection, E: Expandable> RowLock<Expanded<E>> for C
where
    for<'t> Transaction<'t>: Repository<E> + ReadOnlyRepository<Expanded<E>>,
{
    async fn lock_row(&mut self, id: E::Id) -> Result<Expanded<E>, Error> {
        let mut transaction = self.begin().await?;
        Repository::<E>::lock(&mut transaction, id).await?;
        let record = transaction.repository::<Expanded<E>>().fetch_by_id(id).await?;
        transaction.commit().await?;
        Ok(record.data)
    }
}

impl<C, E> Repository<Expanded<E>> for C
where
    E: Expandable,
    C: Repository<E> + ReadOnlyRepository<Expanded<E>>,
    for<'t> Transaction<'t>: Repository<E> + ReadOnlyRepository<Expanded<E>>,
{
    async fn context(&mut self, row: &Expanded<E>, stored: Option<&Record<Expanded<E>>>) -> Result<E::Context, Error> {
        let stored = stored.map(|record| Record {
            id: record.id,
            data: record.entity.clone(),
        });
        Repository::<E>::context(self, &row.entity, stored.as_ref()).await
    }
    async fn insert(&mut self, row: Validated<Expanded<E>>) -> Result<Record<Expanded<E>>, Error> {
        let mut transaction = self.begin().await?;
        let id = Repository::<E>::insert(&mut transaction, Validated::new(row.into_inner().entity))
            .await?
            .id;
        let expanded = transaction.repository::<Expanded<E>>().fetch_by_id(id).await?;
        transaction.commit().await?;
        Ok(expanded)
    }
    async fn update(&mut self, id: E::Id, row: Validated<Expanded<E>>) -> Result<Record<Expanded<E>>, Error> {
        let mut transaction = self.begin().await?;

        Repository::<E>::update(&mut transaction, id, Validated::new(row.into_inner().entity)).await?;
        let expanded = transaction.repository::<Expanded<E>>().fetch_by_id(id).await?;
        transaction.commit().await?;
        Ok(expanded)
    }
    async fn patch(&mut self, id: E::Id, patch: E::Patch) -> Result<Record<Expanded<E>>, Error> {
        let mut transaction = self.begin().await?;
        Repository::<E>::patch(&mut transaction, id, patch).await?;
        let expanded = transaction.repository::<Expanded<E>>().fetch_by_id(id).await?;
        transaction.commit().await?;
        Ok(expanded)
    }
    async fn delete(&mut self, id: E::Id) -> Result<(), Error> {
        Repository::<E>::delete(self, id).await
    }
    async fn deletion_impact(&mut self, id: E::Id) -> Result<Vec<DeletionImpact>, Error> {
        Repository::<E>::deletion_impact(self, id).await
    }
    async fn replace(&mut self, id: E::Id, replacement: E::Id) -> Result<(), Error> {
        Repository::<E>::replace(self, id, replacement).await
    }
}

impl<'r, E> FromRow<'r, PgRow> for Record<Expanded<E>>
where
    E: Expandable + FromRow<'r, PgRow>,
    E::Metadata: FromRow<'r, PgRow>,
    E::Id: sqlx::Decode<'r, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    fn from_row(row: &'r PgRow) -> Result<Self, sqlx::Error> {
        Ok(Record {
            id: sqlx::Row::try_get(row, "id")?,
            data: Expanded {
                entity: E::from_row(row)?,
                metadata: E::Metadata::from_row(row)?,
            },
        })
    }
}
