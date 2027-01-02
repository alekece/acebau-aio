//! Entities kept as numbered versions of a parent, one of which is current.

use sqlx::AssertSqlSafe;

use crate::{
    ChildOf, Connection, Entity, Error, Executor, Identity, ItemKind, ReplacementError, Repository, Transaction,
    impact::{IMPACT_ITEMS_SQL, ItemRow},
    replacement::Replacement,
    types::Positive,
};

/// A version of its parent, numbered from 1: the parent keeps the last number it gave, so a deleted version's number
/// is never given again, and the parent's current version is one of its own. The parent's table holds
/// `current_version_id` and `last_version_number`.
pub(crate) trait Versioned: ChildOf<Self::Parent, Id: PartialEq> {
    /// What it is a version of.
    type Parent: Entity<Id: PartialEq>;

    /// The column of its table holding its parent's identifier.
    const PARENT_KEY: &'static str;

    /// The kind of item a version is in a deletion's impact.
    const ITEM_KIND: ItemKind;

    /// The current version of `parent`; none when it has no version.
    fn current_version_id(parent: &Self::Parent) -> Option<Self::Id>;

    /// Locks the parent `parent_id` until the transaction ends and gives the number of the version to add to it, one
    /// more than the last number it gave, which it keeps as given. Fails with [`Error::NotFound`] when the parent does
    /// not exist, and with [`Error::InvalidValue`] when the number would not fit.
    async fn next_number(
        connection: &mut (impl Connection + Repository<Self::Parent>),
        parent_id: <Self::Parent as Identity>::Id,
    ) -> Result<Positive<i32>, Error> {
        Repository::<Self::Parent>::lock(connection, parent_id).await?;

        let last_number: Option<i32> = sqlx::query_scalar(AssertSqlSafe(format!(
            "SELECT last_version_number FROM {} WHERE id = $1",
            Self::Parent::TABLE,
        )))
        .bind(parent_id)
        .fetch_one(connection.executor())
        .await?;

        let number = Positive::new(last_number.unwrap_or(0).checked_add(1).unwrap_or(0))?;

        sqlx::query(AssertSqlSafe(format!(
            "UPDATE {} SET last_version_number = $2 WHERE id = $1",
            Self::Parent::TABLE,
        )))
        .bind(parent_id)
        .bind(number)
        .execute(connection.executor())
        .await?;

        Ok(number)
    }

    /// Makes the version `id` the current version of its parent `parent_id`.
    async fn make_current(
        connection: &mut impl Connection,
        parent_id: <Self::Parent as Identity>::Id,
        id: Self::Id,
    ) -> Result<(), Error> {
        sqlx::query(AssertSqlSafe(format!(
            "UPDATE {} SET current_version_id = $2 WHERE id = $1",
            Self::Parent::TABLE,
        )))
        .bind(parent_id)
        .bind(id)
        .execute(connection.executor())
        .await?;

        Ok(())
    }

    /// Deletes the version `id` for good; deleting its parent's last version deletes the parent. Fails with
    /// [`Error::NotFound`] when it does not exist, including when it is deleted meanwhile, and with
    /// [`ReplacementError::Required`] naming it when it is its parent's current version and the parent has others.
    async fn delete_version(connection: &mut impl Connection, id: Self::Id) -> Result<(), Error>
    where
        for<'t> Transaction<'t>: Repository<Self> + Repository<Self::Parent>,
    {
        let mut transaction = connection.begin().await?;

        let parent_id = transaction
            .repository::<Self>()
            .fetch_by_id(id)
            .await?
            .parent_id()
            .ok_or(Error::NotFound)?;

        let parent = transaction
            .repository::<Self::Parent>()
            .lock(parent_id)
            .await?
            .into_inner();

        transaction.repository::<Self>().lock(id).await?;

        if Self::current_version_id(&parent) == Some(id) {
            let has_others: bool = sqlx::query_scalar(AssertSqlSafe(format!(
                "SELECT EXISTS (SELECT FROM {} WHERE {} = $1 AND id <> $2)",
                Self::TABLE,
                Self::PARENT_KEY,
            )))
            .bind(parent_id)
            .bind(id)
            .fetch_one(transaction.executor())
            .await?;

            if has_others {
                let version = sqlx::query_as::<_, ItemRow>(AssertSqlSafe(format!(
                    "WITH {IMPACT_ITEMS_SQL} SELECT * FROM impact_items WHERE kind = $2 AND id = $1",
                )))
                .bind(id)
                .bind(Self::ITEM_KIND)
                .fetch_one(transaction.executor())
                .await?;

                return Err(ReplacementError::Required(vec![version.into()]).into());
            }

            sqlx::query(AssertSqlSafe(format!(
                "DELETE FROM {} WHERE id = $1",
                Self::Parent::TABLE
            )))
            .bind(parent_id)
            .execute(transaction.executor())
            .await?;
        } else {
            sqlx::query(AssertSqlSafe(format!("DELETE FROM {} WHERE id = $1", Self::TABLE)))
                .bind(id)
                .execute(transaction.executor())
                .await?;
        }

        transaction.commit().await
    }

    /// Runs `move_references`, which gives what refers to the version `id` the replacement version, another version of
    /// its parent, then makes the replacement current when the version was and deletes the version, in one
    /// transaction. Fails with [`Error::NotFound`] when the version does not exist, with
    /// [`ReplacementError::Unknown`] when the replacement is no other version of its parent, and as `move_references`
    /// does.
    async fn replace_version(
        connection: &mut impl Connection,
        id: Self::Id,
        replacement_id: Self::Id,
        move_references: impl AsyncFnOnce(&mut Transaction<'_>, Replacement<Self::Id>) -> Result<(), Error>,
    ) -> Result<(), Error>
    where
        for<'t> Transaction<'t>: Repository<Self> + Repository<Self::Parent>,
    {
        let mut transaction = connection.begin().await?;

        let parent_id = transaction
            .repository::<Self>()
            .fetch_by_id(id)
            .await?
            .parent_id()
            .ok_or(Error::NotFound)?;

        let parent = transaction
            .repository::<Self::Parent>()
            .lock(parent_id)
            .await?
            .into_inner();

        transaction.repository::<Self>().lock(id).await?;

        let found = transaction
            .repository::<Self>()
            .child(parent_id)
            .fetch_by_id(replacement_id);

        let replacement = Replacement::check(id, replacement_id, found).await?;

        move_references(&mut transaction, replacement).await?;

        if Self::current_version_id(&parent) == Some(id) {
            Self::make_current(&mut transaction, parent_id, replacement_id).await?;
        }

        sqlx::query(AssertSqlSafe(format!("DELETE FROM {} WHERE id = $1", Self::TABLE)))
            .bind(id)
            .execute(transaction.executor())
            .await?;

        transaction.commit().await
    }
}
