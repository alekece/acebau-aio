//! Files kept on disk, such as the 3MF models of printed pieces, with their metadata stored in PostgreSQL.

use std::{
    fs, io,
    num::NonZeroUsize,
    path::{Path, PathBuf},
};

use acebau_unit::DataSize;
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use tempfile::NamedTempFile;
use time::OffsetDateTime;
use tokio::io::AsyncWriteExt;

use crate::{Database, Error, Executor, Identity, ReadOnlyRepository, Record, SqlCompat, types::FileName};

/// The identifier of a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, sqlx::Type)]
#[sqlx(transparent)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(transparent))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct FileId(pub i64);

/// A file kept on disk, such as a piece's 3MF model, as last received.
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

/// A file's metadata and the revision of its content on disk.
#[derive(sqlx::FromRow)]
struct StoredFile {
    #[sqlx(flatten)]
    record: Record<File>,
    revision: i64,
}

/// The directory files are kept in. The database holds their metadata; a file's content is written whole before its
/// metadata is saved, so a failure leaves at most unused content behind, never a file without its content.
#[derive(Debug, Clone)]
pub struct FileStorage {
    directory: PathBuf,
}

/// A file being received into a [`FileStorage`]. Dropping it discards what it received.
#[derive(Debug)]
pub struct Upload {
    name: FileName,
    size: u64,
    content: NamedTempFile,
    writer: tokio::fs::File,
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

impl FileStorage {
    /// The storage in `directory`, created when missing. Fails when it cannot be created.
    pub fn open(directory: impl Into<PathBuf>) -> io::Result<Self> {
        let directory = directory.into();
        let mut missing_directories = Vec::new();
        let mut ancestor = directory.as_path();

        while !ancestor.try_exists()? {
            missing_directories.push(ancestor.to_path_buf());
            ancestor = ancestor
                .parent()
                .filter(|parent| !parent.as_os_str().is_empty())
                .unwrap_or_else(|| Path::new("."));
        }

        fs::create_dir_all(&directory)?;

        for created in missing_directories {
            let parent = created
                .parent()
                .filter(|parent| !parent.as_os_str().is_empty())
                .unwrap_or_else(|| Path::new("."));

            fs::File::open(parent)?.sync_all()?;
        }

        Ok(Self { directory })
    }

    /// Begins receiving a file named `name`. Fails with [`Error::Storage`] when the directory cannot be written.
    pub fn upload(&self, name: FileName) -> Result<Upload, Error> {
        let content = NamedTempFile::new_in(&self.directory).map_err(Error::Storage)?;
        let writer = content.as_file().try_clone().map_err(Error::Storage)?;

        Ok(Upload {
            name,
            size: 0,
            content,
            writer: tokio::fs::File::from_std(writer),
        })
    }

    /// Keeps a received file as a new one, added now. Fails with [`Error::Storage`] when its content cannot be
    /// written.
    pub async fn store<D: Executor>(&self, database: &mut D, upload: Upload) -> Result<Record<File>, Error> {
        let (name, size, content) = upload.finish().await?;
        let mut transaction = database.begin().await?;

        let stored: StoredFile = sqlx::query_as("INSERT INTO files (name, size) VALUES ($1, $2) RETURNING *")
            .bind(name)
            .bind(size)
            .fetch_one(transaction.executor())
            .await?;

        self.keep(content, stored.record.id, stored.revision).await?;
        transaction.commit().await?;

        Ok(stored.record)
    }

    /// Replaces the content and name of the file `id` with a received file, added now; every other file stays as it
    /// is, and the previous content is kept until the replacement is saved. Fails with [`Error::NotFound`] when the
    /// file does not exist, and [`Error::Storage`] when its content cannot be written.
    // On the pool only: the previous content is deleted once the replacement commits, which inside a caller's
    // transaction could still be undone.
    pub async fn replace(&self, database: &mut Database, id: FileId, upload: Upload) -> Result<Record<File>, Error> {
        let (name, size, content) = upload.finish().await?;
        let mut transaction = database.begin().await?;

        let stored: StoredFile = sqlx::query_as(
            "UPDATE files SET name = $2, size = $3, added_at = now(), revision = revision + 1 WHERE id = $1 \
             RETURNING *",
        )
        .bind(id)
        .bind(name)
        .bind(size)
        .fetch_optional(transaction.executor())
        .await?
        .ok_or(Error::NotFound)?;

        self.keep(content, id, stored.revision).await?;
        transaction.commit().await?;

        // Content no file refers to any more only takes space: failing to delete it loses nothing.
        let _ = tokio::fs::remove_file(self.content_path(id, stored.revision - 1)).await;

        Ok(stored.record)
    }

    /// The file `id` and its content. Fails with [`Error::NotFound`] when it does not exist, and
    /// [`Error::Storage`] when its content cannot be read.
    pub async fn read<D: Executor>(
        &self,
        database: &mut D,
        id: FileId,
    ) -> Result<(Record<File>, tokio::fs::File), Error> {
        let stored: StoredFile = sqlx::query_as("SELECT * FROM files WHERE id = $1")
            .bind(id)
            .fetch_optional(database.executor())
            .await?
            .ok_or(Error::NotFound)?;

        let content = tokio::fs::File::open(self.content_path(id, stored.revision))
            .await
            .map_err(Error::Storage)?;

        Ok((stored.record, content))
    }

    /// Moves received `content` to where the `revision` of the file `id` lies, over any content an unsaved
    /// replacement left there.
    async fn keep(&self, content: NamedTempFile, id: FileId, revision: i64) -> Result<(), Error> {
        content
            .persist(self.content_path(id, revision))
            .map_err(|error| Error::Storage(error.error))?;

        let directory = tokio::fs::File::open(&self.directory).await.map_err(Error::Storage)?;
        directory.sync_all().await.map_err(Error::Storage)?;

        Ok(())
    }

    fn content_path(&self, id: FileId, revision: i64) -> PathBuf {
        self.directory.join(format!("{}-{revision}", id.0))
    }
}

impl Upload {
    /// Appends `chunk` to the content received so far. Fails with [`Error::Storage`] when it cannot be written.
    pub async fn write(&mut self, chunk: &[u8]) -> Result<(), Error> {
        self.writer.write_all(chunk).await.map_err(Error::Storage)?;
        self.size += chunk.len() as u64;

        Ok(())
    }

    /// The name, size and content received, written through to the disk.
    async fn finish(mut self) -> Result<(FileName, DataSize, NamedTempFile), Error> {
        self.writer.flush().await.map_err(Error::Storage)?;
        self.writer.sync_all().await.map_err(Error::Storage)?;

        Ok((self.name, DataSize::from_bytes(self.size), self.content))
    }
}
