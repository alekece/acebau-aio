use std::future::Future;

use crate::{Connection, Entity, Error, Record, Transaction, Validated};

/// A request to create a record or patch an existing one.
pub enum Change<'a, E: Entity> {
    Insert(&'a E::New),
    Update(E::Id, E::Patch),
}

/// What gave rise to a validated row: its create input, or the row it replaces.
pub(crate) enum Previous<'a, E: Entity> {
    New(&'a E::New),
    Stored(Record<E>),
}

/// The database operations of a stored entity. Rules involving other records see the same transaction as the write.
pub(crate) trait Stored: Entity + Clone + Send + Sync {
    type Effect: Send;
    fn create(new: &Self::New, transaction: &mut Transaction<'_>) -> impl Future<Output = Result<Self, Error>> + Send;
    fn lock(id: Self::Id, transaction: &mut Transaction<'_>) -> impl Future<Output = Result<Self, Error>> + Send;
    fn apply(
        id: Self::Id,
        stored: &Self,
        patch: Self::Patch,
        transaction: &mut Transaction<'_>,
    ) -> impl Future<Output = Result<Self, Error>> + Send;
    fn check(
        _row: &Validated<Self>,
        _previous: &Previous<'_, Self>,
        _transaction: &mut Transaction<'_>,
    ) -> impl Future<Output = Result<(), Error>> + Send {
        std::future::ready(Ok(()))
    }
    fn write(
        row: Validated<Self>,
        previous: Previous<'_, Self>,
        transaction: &mut Transaction<'_>,
    ) -> impl Future<Output = Result<(Record<Self>, Self::Effect), Error>> + Send;

    fn persist_with(
        transaction: &mut Transaction<'_>,
        change: Change<'_, Self>,
    ) -> impl Future<Output = Result<(Record<Self>, Self::Effect), Error>> + Send
    where
        Self::Id: Copy + Send + Sync,
        Self::Patch: Send,
        Self::New: Sync,
    {
        async move {
            let (candidate, previous) = match change {
                Change::Insert(new) => (Self::create(new, transaction).await?, Previous::New(new)),
                Change::Update(id, patch) => {
                    let stored = Self::lock(id, transaction).await?;
                    let changed = Self::apply(id, &stored, patch, transaction).await?;
                    (changed, Previous::Stored(Record { id, data: stored }))
                }
            };
            let row = candidate.validate()?;
            Self::check(&row, &previous, transaction).await?;
            Self::write(row, previous, transaction).await
        }
    }
}

/// Atomic persistence of a creation or update.
pub trait Writes<E: Entity> {
    fn persist(&mut self, change: Change<'_, E>) -> impl Future<Output = Result<Record<E>, Error>> + Send;
}

impl<C: Connection, E: Stored> Writes<E> for C
where
    E::Id: Copy + Send + Sync,
    E::New: Sync,
    E::Patch: Send,
{
    async fn persist(&mut self, change: Change<'_, E>) -> Result<Record<E>, Error> {
        let mut transaction = self.begin().await?;
        let (record, _) = E::persist_with(&mut transaction, change).await?;
        transaction.commit().await?;
        Ok(record)
    }
}
