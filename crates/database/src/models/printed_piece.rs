//! Printed pieces, the versions of their 3MF model, and their PostgreSQL storage.

use std::{future::Future, num::NonZeroUsize};

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use crate::{
    Connection, Entity, Error, Executor, Identity, ReadOnlyRepository, Record, Repository, SqlCompat,
    models::FileId,
    types::{NonBlank, Positive},
};

/// The identifier of a printed piece.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, sqlx::Type)]
#[sqlx(transparent)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(transparent))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct PrintedPieceId(pub i64);

/// A piece printed in 3D, kept with every version of its 3MF model so an old piece can be printed again.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct PrintedPiece {
    /// Unique among pieces: the product, the piece and the size, such as `ONDRA-SOCLE-M`.
    pub reference: NonBlank,
    pub description: Option<NonBlank>,
    /// The number of the version shown and printed, one of the piece's own; none until the piece has a version.
    #[cfg_attr(feature = "utoipa", schema(value_type = Option<i32>, minimum = 1))]
    pub current_version: Option<Positive<i32>>,
}

/// A printed piece to create, with or without the file of its first version.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Deserialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct NewPrintedPiece {
    /// Unique among pieces.
    pub reference: NonBlank,
    #[cfg_attr(feature = "serde", serde(default))]
    pub description: Option<NonBlank>,
    /// The file of version 1, which no other version holds; without it, the piece has no version yet.
    #[cfg_attr(feature = "serde", serde(default))]
    pub file_id: Option<FileId>,
}

/// The fields of a printed piece to change; a field left out keeps its value, and `null` clears the description.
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
    #[cfg_attr(feature = "serde", serde(default, with = "::serde_with::rust::double_option"))]
    #[cfg_attr(feature = "utoipa", schema(nullable = true))]
    pub description: Option<Option<NonBlank>>,
    /// The number of one of the piece's versions, which becomes current.
    #[cfg_attr(
        feature = "serde",
        serde(default, deserialize_with = "::serde_with::rust::unwrap_or_skip::deserialize")
    )]
    #[cfg_attr(feature = "utoipa", schema(nullable = false, value_type = Option<i32>, minimum = 1))]
    pub current_version: Option<Positive<i32>>,
}

/// A version of a printed piece's 3MF model.
#[derive(Debug, Clone, Copy, PartialEq, Eq, sqlx::FromRow)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct PrintedPieceVersion {
    /// 1 for the first version, then one more than the piece's last.
    #[cfg_attr(feature = "utoipa", schema(value_type = i32, minimum = 1))]
    pub number: Positive<i32>,
    /// Its file, which no other version holds.
    pub file_id: FileId,
}

/// The stored printed pieces with the versions of their model.
pub trait PrintedPieceRepository: Repository<PrintedPiece> {
    /// The versions of the piece `id`, from the first, none when it has no version yet. Fails with
    /// [`Error::NotFound`] when it does not exist.
    fn versions(&mut self, id: PrintedPieceId) -> impl Future<Output = Result<Vec<PrintedPieceVersion>, Error>> + Send;

    /// Adds to the piece `id` a version holding the file `file_id`, numbered after its last one or 1 for its first, and
    /// makes it current.
    /// Fails with [`Error::NotFound`] when the piece does not exist, [`Error::ForeignKeyViolation`] when the file does
    /// not exist, and [`Error::UniqueViolation`] when another version holds it.
    fn add_version(
        &mut self,
        id: PrintedPieceId,
        file_id: FileId,
    ) -> impl Future<Output = Result<PrintedPieceVersion, Error>> + Send;
}

impl Identity for PrintedPiece {
    type Id = PrintedPieceId;
}

impl Entity for PrintedPiece {
    type New = NewPrintedPiece;
    type Patch = PrintedPiecePatch;
}

impl<C: Connection> ReadOnlyRepository<PrintedPiece> for C {
    type Filter = ();

    async fn find(&mut self, (): ()) -> Result<Vec<Record<PrintedPiece>>, Error> {
        let records = sqlx::query_as("SELECT * FROM printed_pieces ORDER BY reference")
            .fetch_all(self.executor())
            .await?;

        Ok(records)
    }

    async fn fetch_by_id(&mut self, id: PrintedPieceId) -> Result<Record<PrintedPiece>, Error> {
        sqlx::query_as("SELECT * FROM printed_pieces WHERE id = $1")
            .bind(id)
            .fetch_optional(self.executor())
            .await?
            .ok_or(Error::NotFound)
    }

    async fn fetch_many(&mut self, ids: &[PrintedPieceId]) -> Result<Vec<Record<PrintedPiece>>, Error> {
        let records = sqlx::query_as("SELECT * FROM printed_pieces WHERE id = ANY($1) ORDER BY reference")
            .bind(ids)
            .fetch_all(self.executor())
            .await?;

        Ok(records)
    }

    async fn count(&mut self) -> Result<usize, Error> {
        let count = sqlx::query_scalar("SELECT count(*) FROM printed_pieces")
            .fetch_one(self.executor())
            .await?;

        usize::from_sql(count)
    }

    async fn fetch_scan(&mut self, offset: usize, size: NonZeroUsize) -> Result<Vec<Record<PrintedPiece>>, Error> {
        let records = sqlx::query_as("SELECT * FROM printed_pieces ORDER BY reference LIMIT $1 OFFSET $2")
            .bind(size.get().to_sql())
            .bind(offset.to_sql())
            .fetch_all(self.executor())
            .await?;

        Ok(records)
    }
}

impl<C: Connection> Repository<PrintedPiece> for C {
    /// Stores a new piece, with its file, when given, as version 1, which is current. Fails with [`Error::UniqueViolation`] when
    /// another piece has its reference or another version holds its file, and [`Error::ForeignKeyViolation`] when the
    /// file does not exist.
    async fn insert(&mut self, new: &NewPrintedPiece) -> Result<Record<PrintedPiece>, Error> {
        let mut transaction = self.begin().await?;

        let record: Record<PrintedPiece> = sqlx::query_as(
            "INSERT INTO printed_pieces (reference, description, current_version) \
             VALUES ($1, $2, CASE WHEN $3::bigint IS NULL THEN NULL ELSE 1 END) RETURNING *",
        )
        .bind(&new.reference)
        .bind(&new.description)
        .bind(new.file_id)
        .fetch_one(transaction.executor())
        .await?;

        if let Some(file_id) = new.file_id {
            sqlx::query("INSERT INTO printed_piece_versions (piece_id, number, file_id) VALUES ($1, 1, $2)")
                .bind(record.id)
                .bind(file_id)
                .execute(transaction.executor())
                .await?;
        }

        transaction.commit().await?;

        Ok(record)
    }

    /// Changes the piece as [`Repository::update`] does. Fails with [`Error::ForeignKeyViolation`] when its current
    /// version is none of its own, once the outermost transaction commits, and with [`Error::UniqueViolation`] when
    /// another piece has its reference.
    async fn update(&mut self, id: PrintedPieceId, patch: PrintedPiecePatch) -> Result<Record<PrintedPiece>, Error> {
        let mut transaction = self.begin().await?;

        let record: Record<PrintedPiece> = sqlx::query_as("SELECT * FROM printed_pieces WHERE id = $1 FOR UPDATE")
            .bind(id)
            .fetch_optional(transaction.executor())
            .await?
            .ok_or(Error::NotFound)?;

        let stored = record.data;
        let piece = PrintedPiece {
            reference: patch.reference.unwrap_or(stored.reference),
            description: patch.description.unwrap_or(stored.description),
            current_version: patch.current_version.or(stored.current_version),
        }
        .validate()?;

        sqlx::query("UPDATE printed_pieces SET reference = $2, description = $3, current_version = $4 WHERE id = $1")
            .bind(id)
            .bind(&piece.reference)
            .bind(&piece.description)
            .bind(piece.current_version)
            .execute(transaction.executor())
            .await?;

        transaction.commit().await?;

        Ok(Record {
            id,
            data: piece.into_inner(),
        })
    }

    /// Deletes the piece for good, with its versions and the metadata of their files.
    async fn delete(&mut self, id: PrintedPieceId) -> Result<(), Error> {
        let mut transaction = self.begin().await?;

        let file_ids: Vec<FileId> =
            sqlx::query_scalar("SELECT file_id FROM printed_piece_versions WHERE piece_id = $1")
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

        sqlx::query("DELETE FROM files WHERE id = ANY($1)")
            .bind(&file_ids)
            .execute(transaction.executor())
            .await?;

        transaction.commit().await?;

        Ok(())
    }
}

impl<C: Connection> PrintedPieceRepository for C {
    async fn versions(&mut self, id: PrintedPieceId) -> Result<Vec<PrintedPieceVersion>, Error> {
        let versions: Vec<PrintedPieceVersion> =
            sqlx::query_as("SELECT number, file_id FROM printed_piece_versions WHERE piece_id = $1 ORDER BY number")
                .bind(id)
                .fetch_all(self.executor())
                .await?;

        if versions.is_empty() {
            ReadOnlyRepository::<PrintedPiece>::fetch_by_id(self, id).await?;
        }

        Ok(versions)
    }

    async fn add_version(&mut self, id: PrintedPieceId, file_id: FileId) -> Result<PrintedPieceVersion, Error> {
        let mut transaction = self.begin().await?;

        sqlx::query("SELECT id FROM printed_pieces WHERE id = $1 FOR UPDATE")
            .bind(id)
            .fetch_optional(transaction.executor())
            .await?
            .ok_or(Error::NotFound)?;

        let version: PrintedPieceVersion = sqlx::query_as(
            "INSERT INTO printed_piece_versions (piece_id, number, file_id) \
             SELECT $1, coalesce(max(number), 0) + 1, $2 FROM printed_piece_versions WHERE piece_id = $1 \
             RETURNING number, file_id",
        )
        .bind(id)
        .bind(file_id)
        .fetch_one(transaction.executor())
        .await?;

        sqlx::query("UPDATE printed_pieces SET current_version = $2 WHERE id = $1")
            .bind(id)
            .bind(version.number)
            .execute(transaction.executor())
            .await?;

        transaction.commit().await?;

        Ok(version)
    }
}
