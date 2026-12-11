//! The metadata of files, such as the 3MF models of printed pieces, whose content a storage keeps under a key.

use std::num::NonZeroUsize;

use acebau_unit::DataSize;
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

use crate::{Error, Executor, Identity, ReadOnlyRepository, Record, SqlCompat, Transaction, types::FileName};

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
}

/// A file's metadata with the key its content is kept under.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct StoredFile {
    #[sqlx(flatten)]
    pub record: Record<File>,
    /// The key the storage gave its content.
    pub storage_key: String,
}

/// A file received whole, ready to be saved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewFile {
    pub name: FileName,
    pub size: DataSize,
    /// The key the storage gave its content.
    pub storage_key: String,
}

/// Reading files with the key of their content.
pub trait FileRepository: ReadOnlyRepository<File> {
    /// The file `id` with the key of its content. Fails with [`Error::NotFound`] when it does not exist.
    fn fetch_stored(&mut self, id: FileId) -> impl Future<Output = Result<StoredFile, Error>> + Send;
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
    async fn fetch_stored(&mut self, id: FileId) -> Result<StoredFile, Error> {
        sqlx::query_as("SELECT * FROM files WHERE id = $1")
            .bind(id)
            .fetch_optional(self.executor())
            .await?
            .ok_or(Error::NotFound)
    }
}

/// Files are written in a transaction, so their metadata commits only once their content is kept.
impl Transaction<'_> {
    /// Saves `new` as a file added now.
    pub async fn insert_stored(&mut self, new: &NewFile) -> Result<Record<File>, Error> {
        let record = sqlx::query_as("INSERT INTO files (name, size, storage_key) VALUES ($1, $2, $3) RETURNING *")
            .bind(&new.name)
            .bind(new.size)
            .bind(&new.storage_key)
            .fetch_one(self.executor())
            .await?;

        Ok(record)
    }

    /// Replaces the file `id` with `new`, added now, and returns it with the key of the content it replaced. Fails
    /// with [`Error::NotFound`] when it does not exist.
    pub async fn replace_stored(&mut self, id: FileId, new: &NewFile) -> Result<StoredFile, Error> {
        sqlx::query_as(
            "UPDATE files SET name = $2, size = $3, storage_key = $4, added_at = now() \
             FROM (SELECT id, storage_key FROM files WHERE id = $1 FOR UPDATE) AS replaced \
             WHERE files.id = replaced.id \
             RETURNING files.id, files.name, files.size, files.added_at, replaced.storage_key",
        )
        .bind(id)
        .bind(&new.name)
        .bind(new.size)
        .bind(&new.storage_key)
        .fetch_optional(self.executor())
        .await?
        .ok_or(Error::NotFound)
    }
}
