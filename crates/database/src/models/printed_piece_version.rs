//! The versions of a printed piece's model, and their PostgreSQL storage.

use std::num::NonZeroUsize;

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use sqlx::{Postgres, query::QueryAs};

use crate::{
    Connection, Entity, Error, Executor, Handle, Identity, ReadOnlyRepository, Record, Repository, SqlCompat,
    handle::AsRepository,
    models::{File, FileId, PrintedPiece, PrintedPieceId},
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
    /// 1 for the piece's first version, then one more than its highest.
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

    /// Deletes those of the files `file_ids` that no version holds any more.
    pub(super) async fn delete_unheld_files(mut self, file_ids: &[FileId]) -> Result<(), Error> {
        sqlx::query(
            "DELETE FROM files WHERE id = ANY($1) \
             AND NOT EXISTS (SELECT FROM printed_piece_versions WHERE file_id = files.id)",
        )
        .bind(file_ids)
        .execute(self.executor())
        .await?;

        Ok(())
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
    /// Adds to the piece a version numbered one more than its highest, and makes it current. Fails with
    /// [`Error::NotFound`] when the piece does not exist or the version to copy is none of its own.
    async fn insert(&mut self, new: &NewPrintedPieceVersion) -> Result<Record<PrintedPieceVersion>, Error> {
        let mut transaction = self.begin().await?;

        transaction
            .repository::<PrintedPiece>()
            .lock(new.printed_piece_id)
            .await?;

        let source = match new.copy_from {
            Some(source_id) => Some(
                transaction
                    .repository::<PrintedPieceVersion>()
                    .fetch_of(new.printed_piece_id, source_id)
                    .await?
                    .data,
            ),
            None => None,
        };

        let file_id = match source.as_ref().and_then(|source| source.file_id) {
            Some(source_file_id) => Some(transaction.repository::<File>().copy(source_file_id).await?.id),
            None => None,
        };

        let record: Record<PrintedPieceVersion> = sqlx::query_as(
            "INSERT INTO printed_piece_versions (printed_piece_id, number, description, file_id) \
             SELECT $1, max(number) + 1, $2, $3 FROM printed_piece_versions WHERE printed_piece_id = $1 RETURNING *",
        )
        .bind(new.printed_piece_id)
        .bind(source.and_then(|source| source.description))
        .bind(file_id)
        .fetch_one(transaction.executor())
        .await?;

        sqlx::query("UPDATE printed_pieces SET current_version_id = $2 WHERE id = $1")
            .bind(new.printed_piece_id)
            .bind(record.id)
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
        let mut transaction = self.begin().await?;

        let stored: PrintedPieceVersion =
            sqlx::query_as("SELECT * FROM printed_piece_versions WHERE id = $1 FOR UPDATE")
                .bind(id)
                .fetch_optional(transaction.executor())
                .await?
                .ok_or(Error::NotFound)?;

        let record = sqlx::query_as(
            "UPDATE printed_piece_versions SET description = $2, file_id = $3 WHERE id = $1 RETURNING *",
        )
        .bind(id)
        .bind(patch.description.unwrap_or(stored.description))
        .bind(patch.file_id.unwrap_or(stored.file_id))
        .fetch_one(transaction.executor())
        .await?;

        transaction
            .repository::<PrintedPieceVersion>()
            .delete_unheld_files(stored.file_id.as_slice())
            .await?;

        transaction.commit().await?;

        Ok(record)
    }

    /// Deletes the version for good, with its file when no other version holds it. When it was current, the piece's
    /// highest remaining version becomes current; when it was the last, the piece is deleted. Fails with
    /// [`Error::NotFound`] when it does not exist, including when it is deleted meanwhile.
    async fn delete(&mut self, id: PrintedPieceVersionId) -> Result<(), Error> {
        let mut transaction = self.begin().await?;

        let printed_piece_id = transaction
            .repository::<PrintedPieceVersion>()
            .fetch_by_id(id)
            .await?
            .data
            .printed_piece_id;

        let piece = transaction.repository::<PrintedPiece>().lock(printed_piece_id).await?;

        let stored: PrintedPieceVersion =
            sqlx::query_as("DELETE FROM printed_piece_versions WHERE id = $1 RETURNING *")
                .bind(id)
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

        transaction
            .repository::<PrintedPieceVersion>()
            .delete_unheld_files(stored.file_id.as_slice())
            .await?;

        transaction.commit().await?;

        Ok(())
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
