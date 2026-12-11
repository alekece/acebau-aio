//! Files, such as the 3MF models of printed pieces: their metadata and the key their content is kept under.

use std::{future::Future, num::NonZeroUsize};

use acebau_unit::DataSize;
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use struct_patch::Patch;
use time::OffsetDateTime;

use crate::{
    Apply, Connection, Entity, Error, Executor, Identity, ReadOnlyRepository, Record, Repository, SqlCompat, Validated,
    models::{PrintedPieceId, PrintedPieceVersionId},
    types::FileName,
};

/// The identifier of a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, sqlx::Type)]
#[sqlx(transparent)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(transparent))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct FileId(pub i64);

/// A file, such as a piece's 3MF model, as last received.
#[derive(Debug, Clone, PartialEq, Eq, Patch, sqlx::FromRow)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
#[patch(attribute(derive(Debug, Default)))]
pub struct File {
    /// The name it was received with, and is downloaded with.
    pub name: FileName,
    /// The size of its content.
    pub size: DataSize,
    /// When its content was received, as an RFC 3339 date and time.
    #[cfg_attr(feature = "serde", serde(serialize_with = "time::serde::rfc3339::serialize"))]
    pub added_at: OffsetDateTime,
    /// The key the storage keeps its content under.
    #[cfg_attr(feature = "serde", serde(skip))]
    #[cfg_attr(feature = "utoipa", schema(ignore))]
    pub storage_key: String,
}

/// Which files to find.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum FileFilter {
    /// Every file.
    #[default]
    All,
    /// The files of the versions of the printed piece `id`; none when it does not exist.
    PrintedPiece(PrintedPieceId),
    /// The file of the version `version_id` of the printed piece `id`; none when it has no file or no such version.
    PrintedPieceVersion(PrintedPieceId, PrintedPieceVersionId),
}

/// The stored files, with their copies and the contents they keep.
pub trait FileRepository: Repository<File> {
    /// Stores a copy of the file `id`, which shares its content until either is replaced. Fails with
    /// [`Error::NotFound`] when it does not exist.
    fn copy(&mut self, id: FileId) -> impl Future<Output = Result<Record<File>, Error>> + Send;

    /// The storage keys of `files` that no stored file keeps any more, once each.
    fn unkept_contents(&mut self, files: &[Record<File>]) -> impl Future<Output = Result<Vec<String>, Error>> + Send;
}

impl Identity for File {
    type Id = FileId;
}

impl Entity for File {
    type New = Validated<Self>;
    type Patch = FilePatch;
}

impl<C: Connection> ReadOnlyRepository<File> for C {
    type Filter = FileFilter;

    async fn find(&mut self, filter: FileFilter) -> Result<Vec<Record<File>>, Error> {
        let query = match filter {
            FileFilter::All => sqlx::query_as("SELECT * FROM files ORDER BY name, id"),
            FileFilter::PrintedPiece(id) => sqlx::query_as(
                "SELECT * FROM files WHERE id IN \
                 (SELECT file_id FROM printed_piece_versions WHERE printed_piece_id = $1) ORDER BY name, id",
            )
            .bind(id),
            FileFilter::PrintedPieceVersion(id, version_id) => sqlx::query_as(
                "SELECT * FROM files WHERE id = \
                 (SELECT file_id FROM printed_piece_versions WHERE printed_piece_id = $1 AND id = $2)",
            )
            .bind(id)
            .bind(version_id),
        };

        Ok(query.fetch_all(self.executor()).await?)
    }

    async fn fetch_by_id(&mut self, id: FileId) -> Result<Record<File>, Error> {
        sqlx::query_as("SELECT * FROM files WHERE id = $1")
            .bind(id)
            .fetch_optional(self.executor())
            .await?
            .ok_or(Error::NotFound)
    }

    async fn fetch_many(&mut self, ids: &[FileId]) -> Result<Vec<Record<File>>, Error> {
        let records = sqlx::query_as("SELECT * FROM files WHERE id = ANY($1) ORDER BY name, id")
            .bind(ids)
            .fetch_all(self.executor())
            .await?;

        Ok(records)
    }

    async fn count(&mut self) -> Result<usize, Error> {
        let count = sqlx::query_scalar("SELECT count(*) FROM files")
            .fetch_one(self.executor())
            .await?;

        usize::from_sql(count)
    }

    async fn fetch_scan(&mut self, offset: usize, size: NonZeroUsize) -> Result<Vec<Record<File>>, Error> {
        let records = sqlx::query_as("SELECT * FROM files ORDER BY name, id LIMIT $1 OFFSET $2")
            .bind(size.get().to_sql())
            .bind(offset.to_sql())
            .fetch_all(self.executor())
            .await?;

        Ok(records)
    }
}

impl<C: Connection> Repository<File> for C {
    async fn insert(&mut self, file: &Validated<File>) -> Result<Record<File>, Error> {
        let record =
            sqlx::query_as("INSERT INTO files (name, size, added_at, storage_key) VALUES ($1, $2, $3, $4) RETURNING *")
                .bind(&file.name)
                .bind(file.size)
                .bind(file.added_at)
                .bind(&file.storage_key)
                .fetch_one(self.executor())
                .await?;

        Ok(record)
    }

    async fn update(&mut self, id: FileId, patch: FilePatch) -> Result<Record<File>, Error> {
        let mut transaction = self.begin().await?;

        let record: Record<File> = sqlx::query_as("SELECT * FROM files WHERE id = $1 FOR UPDATE")
            .bind(id)
            .fetch_optional(transaction.executor())
            .await?
            .ok_or(Error::NotFound)?;

        let file = patch.apply(record.data).validate()?;

        let record = sqlx::query_as(
            "UPDATE files SET name = $2, size = $3, added_at = $4, storage_key = $5 WHERE id = $1 RETURNING *",
        )
        .bind(id)
        .bind(&file.name)
        .bind(file.size)
        .bind(file.added_at)
        .bind(&file.storage_key)
        .fetch_one(transaction.executor())
        .await?;

        transaction.commit().await?;

        Ok(record)
    }

    async fn delete(&mut self, id: FileId) -> Result<(), Error> {
        let result = sqlx::query("DELETE FROM files WHERE id = $1")
            .bind(id)
            .execute(self.executor())
            .await?;

        if result.rows_affected() == 0 {
            return Err(Error::NotFound);
        }

        Ok(())
    }
}

impl<C: Connection> FileRepository for C {
    async fn copy(&mut self, id: FileId) -> Result<Record<File>, Error> {
        sqlx::query_as(
            "INSERT INTO files (name, size, added_at, storage_key) \
             SELECT name, size, added_at, storage_key FROM files WHERE id = $1 FOR SHARE RETURNING *",
        )
        .bind(id)
        .fetch_optional(self.executor())
        .await?
        .ok_or(Error::NotFound)
    }

    async fn unkept_contents(&mut self, files: &[Record<File>]) -> Result<Vec<String>, Error> {
        let storage_keys: Vec<&str> = files.iter().map(|file| file.data.storage_key.as_str()).collect();

        let unkept = sqlx::query_scalar(
            "SELECT DISTINCT storage_key FROM unnest($1::text[]) AS storage_key \
             WHERE NOT EXISTS (SELECT FROM files WHERE files.storage_key = storage_key.storage_key)",
        )
        .bind(&storage_keys)
        .fetch_all(self.executor())
        .await?;

        Ok(unkept)
    }
}
