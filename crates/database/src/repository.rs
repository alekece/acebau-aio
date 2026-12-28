use std::{future::Future, num::NonZeroUsize};

use sqlx::AssertSqlSafe;

use crate::{
    Connection, DeletionImpact, Entity, Error, Identity, IsolationLevel, Page, PageQuery, Record, SqlCompat,
    Transaction, Validated,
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
    fn fetch_by_id(&mut self, id: T::Id) -> impl Future<Output = Result<Record<T>, Error>> + Send
    where
        Self: Connection,
    {
        async move {
            sqlx::query_as(AssertSqlSafe(format!("SELECT * FROM {} WHERE id = $1", T::TABLE)))
                .bind(id)
                .fetch_optional(self.executor())
                .await?
                .ok_or(Error::NotFound)
        }
    }

    /// Fails with [`Error::NotFound`] when the value `id` does not exist.
    fn ensure_exists(&mut self, id: T::Id) -> impl Future<Output = Result<(), Error>> + Send
    where
        Self: Connection,
    {
        async move {
            self.fetch_by_id(id).await?;

            Ok(())
        }
    }

    /// The values `ids` name that exist, each once, in the type's natural order.
    fn fetch_many(&mut self, ids: &[T::Id]) -> impl Future<Output = Result<Vec<Record<T>>, Error>> + Send
    where
        Self: Connection,
    {
        async move {
            let records = sqlx::query_as(AssertSqlSafe(format!(
                "SELECT * FROM {} WHERE id = ANY($1) ORDER BY {}",
                T::TABLE,
                T::ORDER_BY
            )))
            .bind(ids)
            .fetch_all(self.executor())
            .await?;

            Ok(records)
        }
    }

    /// How many values there are.
    fn count(&mut self) -> impl Future<Output = Result<usize, Error>> + Send
    where
        Self: Connection,
    {
        async move {
            let count = sqlx::query_scalar(AssertSqlSafe(format!("SELECT count(*) FROM {}", T::TABLE)))
                .fetch_one(self.executor())
                .await?;

            usize::from_sql(count)
        }
    }

    /// At most `size` values from the `offset`-th, in the type's natural order.
    fn fetch_scan(
        &mut self,
        offset: usize,
        size: NonZeroUsize,
    ) -> impl Future<Output = Result<Vec<Record<T>>, Error>> + Send
    where
        Self: Connection,
    {
        async move {
            let records = sqlx::query_as(AssertSqlSafe(format!(
                "SELECT * FROM {} ORDER BY {} LIMIT $1 OFFSET $2",
                T::TABLE,
                T::ORDER_BY
            )))
            .bind(size.get().to_sql())
            .bind(offset.to_sql())
            .fetch_all(self.executor())
            .await?;

            Ok(records)
        }
    }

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
pub trait Repository<E: Entity>: ReadOnlyRepository<E> {
    /// Stores a new record. Fails with [`Error::UniqueViolation`] when it would
    /// duplicate a unique value, and [`Error::ForeignKeyViolation`] when it refers to a record that does not exist.
    fn insert(&mut self, new: &E::New) -> impl Future<Output = Result<Record<E>, Error>> + Send;

    /// Stores the checked record at `id`, including its related values. The caller must lock `id` and validate the
    /// row against that record's context in the same transaction.
    fn update(&mut self, id: E::Id, row: Validated<E>) -> impl Future<Output = Result<Record<E>, Error>> + Send;

    /// Locks the record until the transaction ends. Fails with [`Error::NotFound`] if it does not exist.
    fn lock(&mut self, id: E::Id) -> impl Future<Output = Result<E, Error>> + Send
    where
        Self: Connection,
    {
        async move {
            sqlx::query_as(sqlx::AssertSqlSafe(format!(
                "SELECT * FROM {} WHERE id = $1 FOR UPDATE",
                E::TABLE
            )))
            .bind(id)
            .fetch_optional(self.executor())
            .await?
            .ok_or(Error::NotFound)
        }
    }

    /// The facts needed to validate `row`, for a new record or the existing record `id`.
    fn context(&mut self, _id: Option<E::Id>, _row: &E) -> impl Future<Output = Result<E::Context, Error>> + Send {
        std::future::ready(Ok(E::Context::default()))
    }

    /// Changes the fields of the record `id` that `patch` holds and keeps the others, atomically: concurrent updates
    /// of other fields are kept. Fails with [`Error::NotFound`] when it does not exist, [`Error::InvalidValue`] when
    /// the patch cannot fit the record or the changed record breaks one of its rules, and as [`Repository::insert`] does.
    fn patch(&mut self, id: E::Id, patch: E::Patch) -> impl Future<Output = Result<Record<E>, Error>> + Send
    where
        Self: Connection,
        for<'t> Transaction<'t>: Repository<E>,
    {
        async move {
            let mut transaction = self.begin().await?;
            let row = transaction.repository::<E>().lock(id).await?;
            let record = transaction.patch_locked(id, row, patch).await?;

            transaction.commit().await?;

            Ok(record)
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
        Self: Connection,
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
}

impl Transaction<'_> {
    /// Applies a patch to the row locked at `id` in this transaction, with the errors of [`Repository::patch`].
    pub(crate) async fn patch_locked<E: Entity>(
        &mut self,
        id: E::Id,
        mut row: E,
        patch: E::Patch,
    ) -> Result<Record<E>, Error>
    where
        Self: Repository<E>,
    {
        row.try_apply(patch)?;

        let context = self.repository::<E>().context(Some(id), &row).await?;

        self.repository::<E>().update(id, row.validate(&context)?).await
    }
}
