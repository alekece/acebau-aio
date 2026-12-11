//! Pieces printed in 3D, kept with every version of their model, and their PostgreSQL storage.

use std::{future::Future, num::NonZeroUsize};

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, Postgres, Row, postgres::PgRow, query::QueryAs};

use crate::{
    Connection, Entity, Error, Executor, Expandable, Expanded, Handle, Identity, ReadOnlyRepository, Record,
    Repository, SqlCompat,
    handle::AsRepository,
    models::{File, FileId},
    types::{NonBlank, Positive},
};

/// The identifier of a printed piece.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, sqlx::Type)]
#[sqlx(transparent)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(transparent))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct PrintedPieceId(pub i64);

/// The identifier of a version of a printed piece.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, sqlx::Type)]
#[sqlx(transparent)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(transparent))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct PrintedPieceVersionId(pub i64);

/// A piece printed in 3D, kept with every version of its model so an old piece can be printed again.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct PrintedPiece {
    /// Unique among pieces: the product, the piece and the size, such as `ONDRA-SOCLE-M`.
    pub reference: NonBlank,
    /// The version shown and printed, one of the piece's own.
    pub current_version_id: PrintedPieceVersionId,
}

/// A printed piece to create, with its version 1, which is current.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Deserialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct NewPrintedPiece {
    /// Unique among pieces.
    pub reference: NonBlank,
    /// The description of version 1.
    #[cfg_attr(feature = "serde", serde(default))]
    pub description: Option<NonBlank>,
    /// The file of version 1, when it has one.
    #[cfg_attr(feature = "serde", serde(default))]
    pub file_id: Option<FileId>,
}

/// The fields of a printed piece to change; a field left out keeps its value.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Deserialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct PrintedPiecePatch {
    #[cfg_attr(
        feature = "serde",
        serde(default, deserialize_with = "::serde_with::rust::unwrap_or_skip::deserialize")
    )]
    #[cfg_attr(feature = "utoipa", schema(nullable = false))]
    pub reference: Option<NonBlank>,
    /// One of the piece's versions, which becomes current.
    #[cfg_attr(
        feature = "serde",
        serde(default, deserialize_with = "::serde_with::rust::unwrap_or_skip::deserialize")
    )]
    #[cfg_attr(feature = "utoipa", schema(nullable = false))]
    pub current_version_id: Option<PrintedPieceVersionId>,
}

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

/// What is read beside a printed piece: its current version.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrintedPieceMetadata {
    pub current_version: PrintedPieceVersion,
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

/// The steps the printed pieces' operations share.
trait PrintedPieceSteps {
    /// The piece `id`, locked until the transaction ends. Fails with [`Error::NotFound`] when it does not exist.
    fn lock_piece(&mut self, id: PrintedPieceId) -> impl Future<Output = Result<PrintedPiece, Error>> + Send;

    /// Deletes those of the files `file_ids` that no version holds any more.
    fn delete_unheld_files(&mut self, file_ids: &[FileId]) -> impl Future<Output = Result<(), Error>> + Send;
}

impl Identity for PrintedPiece {
    type Id = PrintedPieceId;
}

impl Entity for PrintedPiece {
    type New = NewPrintedPiece;
    type Patch = PrintedPiecePatch;
}

impl Expandable for PrintedPiece {
    type Metadata = PrintedPieceMetadata;
}

impl PrintedPiece {
    /// The pieces among `ids`, or every piece without them, ordered by reference, from `offset`, at most `limit`, each
    /// with its current version.
    fn query<'q, O>(
        ids: Option<&'q [PrintedPieceId]>,
        offset: usize,
        limit: Option<NonZeroUsize>,
    ) -> QueryAs<'q, Postgres, O, sqlx::postgres::PgArguments>
    where
        O: for<'r> FromRow<'r, PgRow>,
    {
        sqlx::query_as(
            "SELECT printed_pieces.*, version.number AS current_number, \
             version.description AS current_description, version.file_id AS current_file_id \
             FROM printed_pieces JOIN printed_piece_versions AS version ON version.id = current_version_id \
             WHERE $1::bigint[] IS NULL OR printed_pieces.id = ANY($1) \
             ORDER BY reference LIMIT $2 OFFSET $3",
        )
        .bind(ids)
        .bind(limit.map(|limit| limit.get().to_sql()))
        .bind(offset.to_sql())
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

impl FromRow<'_, PgRow> for PrintedPieceMetadata {
    fn from_row(row: &PgRow) -> Result<Self, sqlx::Error> {
        Ok(Self {
            current_version: PrintedPieceVersion {
                printed_piece_id: row.try_get("id")?,
                number: row.try_get("current_number")?,
                description: row.try_get("current_description")?,
                file_id: row.try_get("current_file_id")?,
            },
        })
    }
}

impl<C: Connection> ReadOnlyRepository<PrintedPiece> for C {
    type Filter = ();

    async fn find(&mut self, (): ()) -> Result<Vec<Record<PrintedPiece>>, Error> {
        Ok(PrintedPiece::query(None, 0, None).fetch_all(self.executor()).await?)
    }

    async fn fetch_by_id(&mut self, id: PrintedPieceId) -> Result<Record<PrintedPiece>, Error> {
        PrintedPiece::query(Some(&[id]), 0, None)
            .fetch_optional(self.executor())
            .await?
            .ok_or(Error::NotFound)
    }

    async fn fetch_many(&mut self, ids: &[PrintedPieceId]) -> Result<Vec<Record<PrintedPiece>>, Error> {
        Ok(PrintedPiece::query(Some(ids), 0, None)
            .fetch_all(self.executor())
            .await?)
    }

    async fn count(&mut self) -> Result<usize, Error> {
        let count = sqlx::query_scalar("SELECT count(*) FROM printed_pieces")
            .fetch_one(self.executor())
            .await?;

        usize::from_sql(count)
    }

    async fn fetch_scan(&mut self, offset: usize, size: NonZeroUsize) -> Result<Vec<Record<PrintedPiece>>, Error> {
        Ok(PrintedPiece::query(None, offset, Some(size))
            .fetch_all(self.executor())
            .await?)
    }
}

impl<C: Connection> ReadOnlyRepository<Expanded<PrintedPiece>> for C {
    type Filter = ();

    async fn find(&mut self, (): ()) -> Result<Vec<Record<Expanded<PrintedPiece>>>, Error> {
        Ok(PrintedPiece::query(None, 0, None).fetch_all(self.executor()).await?)
    }

    async fn fetch_by_id(&mut self, id: PrintedPieceId) -> Result<Record<Expanded<PrintedPiece>>, Error> {
        PrintedPiece::query(Some(&[id]), 0, None)
            .fetch_optional(self.executor())
            .await?
            .ok_or(Error::NotFound)
    }

    async fn fetch_many(&mut self, ids: &[PrintedPieceId]) -> Result<Vec<Record<Expanded<PrintedPiece>>>, Error> {
        Ok(PrintedPiece::query(Some(ids), 0, None)
            .fetch_all(self.executor())
            .await?)
    }

    async fn count(&mut self) -> Result<usize, Error> {
        self.repository::<PrintedPiece>().count().await
    }

    async fn fetch_scan(
        &mut self,
        offset: usize,
        size: NonZeroUsize,
    ) -> Result<Vec<Record<Expanded<PrintedPiece>>>, Error> {
        Ok(PrintedPiece::query(None, offset, Some(size))
            .fetch_all(self.executor())
            .await?)
    }
}

impl<C: Connection> Repository<PrintedPiece> for C {
    /// Stores a new piece with its version 1, which is current. Fails with [`Error::UniqueViolation`] when another
    /// piece has its reference, and [`Error::ForeignKeyViolation`] when the file does not exist.
    async fn insert(&mut self, new: &NewPrintedPiece) -> Result<Record<PrintedPiece>, Error> {
        let mut transaction = self.begin().await?;

        let record: Record<PrintedPiece> = sqlx::query_as(
            "INSERT INTO printed_pieces (reference, current_version_id) \
             VALUES ($1, nextval(pg_get_serial_sequence('printed_piece_versions', 'id'))) RETURNING *",
        )
        .bind(&new.reference)
        .fetch_one(transaction.executor())
        .await?;

        sqlx::query(
            "INSERT INTO printed_piece_versions (id, printed_piece_id, number, description, file_id) \
             VALUES ($1, $2, 1, $3, $4)",
        )
        .bind(record.data.current_version_id)
        .bind(record.id)
        .bind(&new.description)
        .bind(new.file_id)
        .execute(transaction.executor())
        .await?;

        transaction.commit().await?;

        Ok(record)
    }

    /// Changes the piece as [`Repository::update`] does. Fails with [`Error::ForeignKeyViolation`] when the current
    /// version is none of its own, and [`Error::UniqueViolation`] when another piece has its reference.
    async fn update(&mut self, id: PrintedPieceId, patch: PrintedPiecePatch) -> Result<Record<PrintedPiece>, Error> {
        let mut transaction = self.begin().await?;

        // The current version is checked at once, so one that is none of the piece's is refused as such.
        sqlx::query("SET CONSTRAINTS printed_pieces_current_version_fkey IMMEDIATE")
            .execute(transaction.executor())
            .await?;

        let record = sqlx::query_as(
            "UPDATE printed_pieces SET reference = coalesce($2, reference), \
             current_version_id = coalesce($3, current_version_id) WHERE id = $1 RETURNING *",
        )
        .bind(id)
        .bind(&patch.reference)
        .bind(patch.current_version_id)
        .fetch_optional(transaction.executor())
        .await?
        .ok_or(Error::NotFound)?;

        sqlx::query("SET CONSTRAINTS printed_pieces_current_version_fkey DEFERRED")
            .execute(transaction.executor())
            .await?;

        transaction.commit().await?;

        Ok(record)
    }

    /// Deletes the piece for good, with its versions and the files no other version holds.
    async fn delete(&mut self, id: PrintedPieceId) -> Result<(), Error> {
        let mut transaction = self.begin().await?;

        let file_ids: Vec<FileId> = sqlx::query_scalar(
            "SELECT file_id FROM printed_piece_versions WHERE printed_piece_id = $1 AND file_id IS NOT NULL",
        )
        .bind(id)
        .fetch_all(transaction.executor())
        .await?;

        let result = sqlx::query("DELETE FROM printed_pieces WHERE id = $1")
            .bind(id)
            .execute(transaction.executor())
            .await?;

        if result.rows_affected() == 0 {
            return Err(Error::NotFound);
        }

        transaction.delete_unheld_files(&file_ids).await?;
        transaction.commit().await?;

        Ok(())
    }
}

impl<C: Connection> Handle<'_, C, PrintedPiece, AsRepository> {
    /// The files of the versions of the piece `id`, each once; none when it does not exist.
    pub async fn files(self, id: PrintedPieceId) -> Result<Vec<Record<File>>, Error> {
        let records = sqlx::query_as(
            "SELECT * FROM files WHERE id IN \
             (SELECT file_id FROM printed_piece_versions WHERE printed_piece_id = $1) ORDER BY name, id",
        )
        .bind(id)
        .fetch_all(self.connection.executor())
        .await?;

        Ok(records)
    }
}

impl<C: Connection> Handle<'_, C, PrintedPieceVersion, AsRepository> {
    /// The version `id` of the piece `printed_piece_id`. Fails with [`Error::NotFound`] when the piece has no such
    /// version.
    pub async fn fetch_of(
        self,
        printed_piece_id: PrintedPieceId,
        id: PrintedPieceVersionId,
    ) -> Result<Record<PrintedPieceVersion>, Error> {
        let filter = PrintedPieceVersionFilter {
            printed_piece: Some(printed_piece_id),
        };

        PrintedPieceVersion::query(filter, Some(&[id]), 0, None)
            .fetch_optional(self.connection.executor())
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
    /// Adds to the piece a version numbered one more than its highest, and makes it current. Fails with
    /// [`Error::NotFound`] when the piece does not exist or the version to copy is none of its own.
    async fn insert(&mut self, new: &NewPrintedPieceVersion) -> Result<Record<PrintedPieceVersion>, Error> {
        let mut transaction = self.begin().await?;
        transaction.lock_piece(new.printed_piece_id).await?;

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

        transaction.delete_unheld_files(stored.file_id.as_slice()).await?;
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
        let piece = transaction.lock_piece(printed_piece_id).await?;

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

        transaction.delete_unheld_files(stored.file_id.as_slice()).await?;
        transaction.commit().await?;

        Ok(())
    }
}

impl<C: Connection> PrintedPieceSteps for C {
    async fn lock_piece(&mut self, id: PrintedPieceId) -> Result<PrintedPiece, Error> {
        sqlx::query_as("SELECT * FROM printed_pieces WHERE id = $1 FOR UPDATE")
            .bind(id)
            .fetch_optional(self.executor())
            .await?
            .ok_or(Error::NotFound)
    }

    async fn delete_unheld_files(&mut self, file_ids: &[FileId]) -> Result<(), Error> {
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
