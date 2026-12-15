//! The versions of a printed piece's model, and their PostgreSQL storage.

use std::num::NonZeroUsize;

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use sqlx::{Postgres, query::QueryAs};

use crate::{
    Connection, Entity, Error, Executor, Handle, Identity, ReadOnlyRepository, Record, Repository, SqlCompat,
    handle::AsRepository,
    models::{File, FileId, PrintProfile, PrintedPiece, PrintedPieceId},
    types::{NonBlank, Positive},
};

/// The identifier of a version of a printed piece.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, sqlx::Type)]
#[sqlx(transparent)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(transparent))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct PrintedPieceVersionId(pub i64);

/// A version of a printed piece's model.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct PrintedPieceVersion {
    /// The piece it is a version of.
    pub printed_piece_id: PrintedPieceId,
    /// 1 for the piece's first version, then one more than the last number the piece gave; never given again once
    /// the version is deleted.
    #[cfg_attr(feature = "utoipa", schema(value_type = i32, minimum = 1))]
    pub number: Positive<i32>,
    /// Notes that hold for this version, such as how to lay it on the plate.
    pub description: Option<NonBlank>,
    /// Its 3MF model, when it has one.
    pub file_id: Option<FileId>,
}

/// A version to add to a printed piece: blank, or a copy of one of the piece's versions but for its number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NewPrintedPieceVersion {
    /// The piece to add it to.
    pub printed_piece_id: PrintedPieceId,
    /// The version of the same piece to copy: its description, and its file as a copy sharing its content. Without
    /// it, the version starts blank.
    pub copy_from: Option<PrintedPieceVersionId>,
    /// Whether a copy also starts with copies of the print profiles of the version it copies.
    pub copy_print_profiles: bool,
}

/// The fields of a version to change; a field left out keeps its value, and `null` clears it.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Deserialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct PrintedPieceVersionPatch {
    #[cfg_attr(feature = "serde", serde(default, with = "::serde_with::rust::double_option"))]
    #[cfg_attr(feature = "utoipa", schema(nullable = true))]
    pub description: Option<Option<NonBlank>>,
    #[cfg_attr(feature = "serde", serde(default, with = "::serde_with::rust::double_option"))]
    #[cfg_attr(feature = "utoipa", schema(nullable = true))]
    pub file_id: Option<Option<FileId>>,
}

/// Which versions to find.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct PrintedPieceVersionFilter {
    /// Only the versions of the printed piece with this identifier.
    pub printed_piece: Option<PrintedPieceId>,
}

impl PrintedPieceVersionFilter {
    /// The versions of the printed piece `printed_piece_id`.
    pub fn from_printed_piece(printed_piece_id: PrintedPieceId) -> Self {
        Self::default().with_printed_piece(printed_piece_id)
    }

    /// This filter narrowed to the versions of the printed piece `printed_piece_id`.
    pub const fn with_printed_piece(mut self, printed_piece_id: PrintedPieceId) -> Self {
        self.printed_piece = Some(printed_piece_id);
        self
    }
}

impl Identity for PrintedPieceVersion {
    type Id = PrintedPieceVersionId;
}

impl Entity for PrintedPieceVersion {
    type New = NewPrintedPieceVersion;
    type Patch = PrintedPieceVersionPatch;
}

impl PrintedPieceVersion {
    /// The versions among `ids`, or every version without them, that `filter` keeps, ordered by piece then number,
    /// from `offset`, at most `limit`.
    fn query<'q>(
        filter: PrintedPieceVersionFilter,
        ids: Option<&'q [PrintedPieceVersionId]>,
        offset: usize,
        limit: Option<NonZeroUsize>,
    ) -> QueryAs<'q, Postgres, Record<Self>, sqlx::postgres::PgArguments> {
        sqlx::query_as(
            "SELECT * FROM printed_piece_versions \
             WHERE ($1::bigint IS NULL OR printed_piece_id = $1) AND ($2::bigint[] IS NULL OR id = ANY($2)) \
             ORDER BY printed_piece_id, number LIMIT $3 OFFSET $4",
        )
        .bind(filter.printed_piece)
        .bind(ids)
        .bind(limit.map(|limit| limit.get().to_sql()))
        .bind(offset.to_sql())
    }
}

impl<C: Connection> Handle<'_, C, PrintedPieceVersion, AsRepository> {
    /// The version `id` of the piece `printed_piece_id`. Fails with [`Error::NotFound`] when the piece has no such
    /// version.
    pub async fn fetch_of(
        mut self,
        printed_piece_id: PrintedPieceId,
        id: PrintedPieceVersionId,
    ) -> Result<Record<PrintedPieceVersion>, Error> {
        PrintedPieceVersion::query(
            PrintedPieceVersionFilter::from_printed_piece(printed_piece_id),
            Some(&[id]),
            0,
            None,
        )
        .fetch_optional(self.executor())
        .await?
        .ok_or(Error::NotFound)
    }
}

impl<C: Connection> ReadOnlyRepository<PrintedPieceVersion> for C {
    type Filter = PrintedPieceVersionFilter;

    async fn find(&mut self, filter: PrintedPieceVersionFilter) -> Result<Vec<Record<PrintedPieceVersion>>, Error> {
        Ok(PrintedPieceVersion::query(filter, None, 0, None)
            .fetch_all(self.executor())
            .await?)
    }

    async fn fetch_by_id(&mut self, id: PrintedPieceVersionId) -> Result<Record<PrintedPieceVersion>, Error> {
        PrintedPieceVersion::query(PrintedPieceVersionFilter::default(), Some(&[id]), 0, None)
            .fetch_optional(self.executor())
            .await?
            .ok_or(Error::NotFound)
    }

    async fn fetch_many(&mut self, ids: &[PrintedPieceVersionId]) -> Result<Vec<Record<PrintedPieceVersion>>, Error> {
        Ok(
            PrintedPieceVersion::query(PrintedPieceVersionFilter::default(), Some(ids), 0, None)
                .fetch_all(self.executor())
                .await?,
        )
    }

    async fn count(&mut self) -> Result<usize, Error> {
        let count = sqlx::query_scalar("SELECT count(*) FROM printed_piece_versions")
            .fetch_one(self.executor())
            .await?;

        usize::from_sql(count)
    }

    async fn fetch_scan(
        &mut self,
        offset: usize,
        size: NonZeroUsize,
    ) -> Result<Vec<Record<PrintedPieceVersion>>, Error> {
        Ok(
            PrintedPieceVersion::query(PrintedPieceVersionFilter::default(), None, offset, Some(size))
                .fetch_all(self.executor())
                .await?,
        )
    }
}

impl<C: Connection> Repository<PrintedPieceVersion> for C {
    /// Adds to the piece a version numbered one more than the last number it gave, and makes it current. Fails with
    /// [`Error::NotFound`] when the piece does not exist or the version to copy is none of its own.
    async fn insert(&mut self, new: &NewPrintedPieceVersion) -> Result<Record<PrintedPieceVersion>, Error> {
        let mut transaction = self.begin().await?;

        let piece = transaction
            .repository::<PrintedPiece>()
            .lock(new.printed_piece_id)
            .await?;

        let number = Positive::new(*piece.last_version_number + 1)?;

        let source = match new.copy_from {
            Some(source_id) => Some(
                transaction
                    .repository::<PrintedPieceVersion>()
                    .fetch_of(new.printed_piece_id, source_id)
                    .await?,
            ),
            None => None,
        };

        let file_id = match source.as_ref().and_then(|source| source.file_id) {
            Some(source_file_id) => Some(transaction.repository::<File>().copy(source_file_id).await?.id),
            None => None,
        };

        let record: Record<PrintedPieceVersion> = sqlx::query_as(
            "INSERT INTO printed_piece_versions (printed_piece_id, number, description, file_id) \
             VALUES ($1, $2, $3, $4) RETURNING *",
        )
        .bind(new.printed_piece_id)
        .bind(number)
        .bind(source.as_ref().and_then(|source| source.description.clone()))
        .bind(file_id)
        .fetch_one(transaction.executor())
        .await?;

        if let Some(source) = source.filter(|_| new.copy_print_profiles) {
            transaction
                .repository::<PrintProfile>()
                .copy_all(source.id, record.id)
                .await?;
        }

        sqlx::query("UPDATE printed_pieces SET current_version_id = $2, last_version_number = $3 WHERE id = $1")
            .bind(new.printed_piece_id)
            .bind(record.id)
            .bind(number)
            .execute(transaction.executor())
            .await?;

        transaction.commit().await?;

        Ok(record)
    }

    /// Changes the version as [`Repository::update`] does, deleting the file it held when it gives it up and no other
    /// version holds it. Fails with [`Error::ForeignKeyViolation`] when the file does not exist.
    async fn update(
        &mut self,
        id: PrintedPieceVersionId,
        patch: PrintedPieceVersionPatch,
    ) -> Result<Record<PrintedPieceVersion>, Error> {
        let piece_id = self
            .repository::<PrintedPieceVersion>()
            .fetch_by_id(id)
            .await?
            .printed_piece_id;

        let (version, _) = self
            .repository::<PrintedPieceVersion>()
            .update_of(piece_id, id, patch)
            .await?;

        Ok(version)
    }

    /// Deletes the version for good, with its print profiles, the recipe lines using it and its file when no other
    /// version holds it. When it was current, the piece's highest remaining version becomes current; when it was the
    /// last, the piece is deleted.
    /// Fails with [`Error::NotFound`] when it does not exist, including when it is deleted meanwhile.
    async fn delete(&mut self, id: PrintedPieceVersionId) -> Result<(), Error> {
        let piece_id = self
            .repository::<PrintedPieceVersion>()
            .fetch_by_id(id)
            .await?
            .printed_piece_id;

        self.repository::<PrintedPieceVersion>().delete_of(piece_id, id).await?;

        Ok(())
    }
}

impl<C: Connection> Handle<'_, C, PrintedPieceVersion, AsRepository> {
    /// Changes the version as [`Repository::update`] does and returns the storage keys of the files it removes.
    /// Fails with [`Error::NotFound`] for another piece's version.
    /// After the outermost transaction commits, check which keys are still kept before discarding contents.
    pub async fn update_of(
        mut self,
        printed_piece_id: PrintedPieceId,
        id: PrintedPieceVersionId,
        patch: PrintedPieceVersionPatch,
    ) -> Result<(Record<PrintedPieceVersion>, Vec<String>), Error> {
        let mut transaction = self.begin().await?;

        let stored: PrintedPieceVersion =
            sqlx::query_as("SELECT * FROM printed_piece_versions WHERE id = $1 AND printed_piece_id = $2 FOR UPDATE")
                .bind(id)
                .bind(printed_piece_id)
                .fetch_optional(transaction.executor())
                .await?
                .ok_or(Error::NotFound)?;

        let record: Record<PrintedPieceVersion> = sqlx::query_as(
            "UPDATE printed_piece_versions SET description = $2, file_id = $3 WHERE id = $1 RETURNING *",
        )
        .bind(id)
        .bind(patch.description.unwrap_or(stored.description))
        .bind(patch.file_id.unwrap_or(stored.file_id))
        .fetch_one(transaction.executor())
        .await?;

        let removed_file_keys = if stored.file_id == record.file_id {
            Vec::new()
        } else {
            transaction
                .repository::<File>()
                .delete_unheld(stored.file_id.as_slice())
                .await?
        };

        transaction.commit().await?;

        Ok((record, removed_file_keys))
    }

    /// Deletes the version as [`Repository::delete`] does and returns the storage keys of the files it removes.
    /// Fails with [`Error::NotFound`] for another piece's version.
    /// After the outermost transaction commits, check which keys are still kept before discarding contents.
    pub async fn delete_of(
        mut self,
        printed_piece_id: PrintedPieceId,
        id: PrintedPieceVersionId,
    ) -> Result<Vec<String>, Error> {
        let mut transaction = self.begin().await?;
        let piece = transaction.repository::<PrintedPiece>().lock(printed_piece_id).await?;

        let file_id: Option<FileId> = sqlx::query_scalar(
            "DELETE FROM printed_piece_versions WHERE id = $1 AND printed_piece_id = $2 RETURNING file_id",
        )
        .bind(id)
        .bind(printed_piece_id)
        .fetch_optional(transaction.executor())
        .await?
        .ok_or(Error::NotFound)?;

        if piece.current_version_id == id {
            let highest_version_id: Option<PrintedPieceVersionId> = sqlx::query_scalar(
                "SELECT id FROM printed_piece_versions WHERE printed_piece_id = $1 ORDER BY number DESC LIMIT 1",
            )
            .bind(printed_piece_id)
            .fetch_optional(transaction.executor())
            .await?;

            match highest_version_id {
                Some(highest_version_id) => {
                    sqlx::query("UPDATE printed_pieces SET current_version_id = $2 WHERE id = $1")
                        .bind(printed_piece_id)
                        .bind(highest_version_id)
                        .execute(transaction.executor())
                        .await?;
                }
                None => {
                    sqlx::query("DELETE FROM printed_pieces WHERE id = $1")
                        .bind(printed_piece_id)
                        .execute(transaction.executor())
                        .await?;
                }
            }
        }

        let removed_file_keys = transaction
            .repository::<File>()
            .delete_unheld(file_id.as_slice())
            .await?;

        transaction.commit().await?;

        Ok(removed_file_keys)
    }
}

#[cfg(test)]
mod tests {
    use sqlx::PgPool;

    use super::*;
    use crate::{
        Database,
        testing::{assert_repository_contract, name, piece},
    };

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn follows_the_repository_contract(pool: PgPool) {
        let mut database = Database::from(pool);
        let base = database
            .repository::<PrintedPiece>()
            .insert(&piece("Base"))
            .await
            .unwrap();

        assert_repository_contract::<PrintedPieceVersion, _, _>(
            &mut database,
            [2, 3, 4].map(|number| {
                (
                    NewPrintedPieceVersion {
                        printed_piece_id: base.id,
                        copy_from: None,
                        copy_print_profiles: false,
                    },
                    PrintedPieceVersion {
                        printed_piece_id: base.id,
                        number: Positive::new(number).unwrap(),
                        description: None,
                        file_id: None,
                    },
                )
            }),
            Clone::clone,
            || PrintedPieceVersionPatch {
                description: Some(Some(name("Wide"))),
                ..Default::default()
            },
            |row| row.description = Some(name("Wide")),
            |row| &row.number,
        )
        .await;
    }
}
