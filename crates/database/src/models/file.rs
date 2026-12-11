//! Files, such as the 3MF models of printed pieces: their metadata and the key their content is kept under.

use std::num::NonZeroUsize;

use acebau_unit::DataSize;
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, Row};
use time::OffsetDateTime;

use crate::{Error, Executor, Identity, ReadOnlyRepository, Record, SqlCompat, types::FileName};

/// The identifier of a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, sqlx::Type)]
#[sqlx(transparent)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(transparent))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct FileId(pub i64);

/// A file, such as a piece's 3MF model, as last received.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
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

/// The operations writing files.
pub trait FileRepository: ReadOnlyRepository<File> {
    /// Saves a file named `name`, of `size`, whose content is kept under `storage_key`, as added now.
    fn insert_file(
        &mut self,
        name: &FileName,
        size: DataSize,
        storage_key: &str,
    ) -> impl Future<Output = Result<Record<File>, Error>> + Send;

    /// Replaces the file `id` with one named `name`, of `size`, whose content is kept under `storage_key`, added
    /// now. Returns it with the storage key of the content it replaced. Fails with [`Error::NotFound`] when it does
    /// not exist.
    fn replace_file(
        &mut self,
        id: FileId,
        name: &FileName,
        size: DataSize,
        storage_key: &str,
    ) -> impl Future<Output = Result<(Record<File>, String), Error>> + Send;
}

impl Identity for File {
    type Id = FileId;
}

impl<D: Executor> ReadOnlyRepository<File> for D {
    type Filter = ();

    async fn find(&mut self, (): ()) -> Result<Vec<Record<File>>, Error> {
        let records = sqlx::query_as("SELECT * FROM files ORDER BY name, id")
            .fetch_all(self.executor())
            .await?;

        Ok(records)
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

impl<D: Executor> FileRepository for D {
    async fn insert_file(&mut self, name: &FileName, size: DataSize, storage_key: &str) -> Result<Record<File>, Error> {
        let record = sqlx::query_as("INSERT INTO files (name, size, storage_key) VALUES ($1, $2, $3) RETURNING *")
            .bind(name)
            .bind(size)
            .bind(storage_key)
            .fetch_one(self.executor())
            .await?;

        Ok(record)
    }

    async fn replace_file(
        &mut self,
        id: FileId,
        name: &FileName,
        size: DataSize,
        storage_key: &str,
    ) -> Result<(Record<File>, String), Error> {
        let row = sqlx::query(
            "UPDATE files SET name = $2, size = $3, storage_key = $4, added_at = now() \
             FROM (SELECT id, storage_key FROM files WHERE id = $1 FOR UPDATE) AS replaced \
             WHERE files.id = replaced.id \
             RETURNING files.*, replaced.storage_key AS replaced_storage_key",
        )
        .bind(id)
        .bind(name)
        .bind(size)
        .bind(storage_key)
        .fetch_optional(self.executor())
        .await?
        .ok_or(Error::NotFound)?;

        Ok((Record::from_row(&row)?, row.try_get("replaced_storage_key")?))
    }
}
