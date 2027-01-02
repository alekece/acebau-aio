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

/// The write step of a locked patch.
pub(crate) trait Update<E: Entity> {
    /// Stores the checked record at `id`, including its related values. The caller must lock `id` and validate the
    /// row against that record's context in the same transaction.
    fn update(&mut self, id: E::Id, row: Validated<E>) -> impl Future<Output = Result<Record<E>, Error>> + Send;
}

/// The stored records of type `E`, read and written. Replacement requires a separate [`Replace`] implementation.
///
/// ```compile_fail
/// use acebau_database::{Database, Repository, models::{File, FileId}};
/// async fn substitute(db: &mut Database, a: FileId, b: FileId) {
///     Repository::<File>::replace(db, a, b).await.unwrap();
/// }
/// ```
///
/// Only a patch can update a record. A validated entity alone lacks the record's lock and context.
///
/// ```compile_fail
/// use acebau_database::{Database, Entity, Repository, models::{ProductVersion, ProductVersionId}};
/// async fn overwrite(db: &mut Database, id: ProductVersionId, row: ProductVersion) {
///     Repository::<ProductVersion>::update(db, id, row.validate(&()).unwrap()).await.unwrap();
/// }
/// ```
///
/// ```compile_fail
/// use acebau_database::{Entity, Repository, models::{ProductVersion, ProductVersionId}};
/// async fn overwrite<C: Repository<ProductVersion>>(db: &mut C, id: ProductVersionId, row: ProductVersion) {
///     db.update(id, row.validate(&()).unwrap()).await.unwrap();
/// }
/// ```
#[expect(private_bounds, reason = "only the database crate can write the patched row")]
pub trait Repository<E: Entity>: ReadOnlyRepository<E> + Update<E> {
    /// Stores a new record. Fails with [`Error::UniqueViolation`] when it would
    /// duplicate a unique value, and [`Error::ForeignKeyViolation`] when it refers to a record that does not exist.
    fn insert(&mut self, new: &E::New) -> impl Future<Output = Result<Record<E>, Error>> + Send;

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
            let record = transaction.repository::<E>().lock(id).await?.patch(patch).await?;

            transaction.commit().await?;

            Ok(record)
        }
    }

    /// Deletes the record `id` for good. Fails with [`Error::NotFound`] when it does not exist.
    fn delete(&mut self, id: E::Id) -> impl Future<Output = Result<(), Error>> + Send;
}

/// A repository that can list the effects of deleting a record. The default is for records whose
/// deletion touches no other item.
pub trait PreviewDeletion<E: Entity>: Repository<E> {
    /// What deleting `id` touches, by kind then label, each item with what it takes along. Fails with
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
}

/// A repository that can replace one record of type `E` with another.
pub trait Replace<E: Entity>: Repository<E> {
    /// Transfers references to `replacement_id` and deletes `id` with its parts in one transaction.
    /// Fails with [`Error::NotFound`] when `id` does not exist and [`Error::Replacement`] when
    /// `replacement_id` cannot take its place. On failure both records and their references are unchanged.
    fn replace(&mut self, id: E::Id, replacement_id: E::Id) -> impl Future<Output = Result<(), Error>> + Send;
}
