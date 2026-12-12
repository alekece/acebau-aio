//! Files, such as the 3MF models of printed pieces: their metadata and the key their content is kept under.

use std::num::NonZeroUsize;

use acebau_unit::DataSize;
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use struct_patch::Patch;
use time::OffsetDateTime;

use crate::{
    Apply, Connection, Entity, Error, Executor, Handle, Identity, ReadOnlyRepository, Record, Repository, SqlCompat,
    Validated, handle::AsRepository, types::FileName,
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

impl Identity for File {
    type Id = FileId;
}

impl Entity for File {
    type New = Validated<Self>;
    type Patch = FilePatch;
}

impl<C: Connection> ReadOnlyRepository<File> for C {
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
        let (file, _) = self.repository::<File>().update_releasing_contents(id, patch).await?;

        Ok(file)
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

impl<C: Connection> Handle<'_, C, File, AsRepository> {
    /// Stores a copy of the file `id`, which shares its content until either is replaced. Fails with
    /// [`Error::NotFound`] when it does not exist.
    pub async fn copy(mut self, id: FileId) -> Result<Record<File>, Error> {
        sqlx::query_as(
            "INSERT INTO files (name, size, added_at, storage_key) \
             SELECT name, size, added_at, storage_key FROM files WHERE id = $1 FOR SHARE RETURNING *",
        )
        .bind(id)
        .fetch_optional(self.executor())
        .await?
        .ok_or(Error::NotFound)
    }

    /// Changes the file as [`Repository::update`] does and returns the keys no copy keeps after the change.
    /// Discard their contents only after the outermost transaction commits.
    pub async fn update_releasing_contents(
        mut self,
        id: FileId,
        patch: FilePatch,
    ) -> Result<(Record<File>, Vec<String>), Error> {
        let mut transaction = self.begin().await?;

        let record: Record<File> = sqlx::query_as("SELECT * FROM files WHERE id = $1 FOR UPDATE")
            .bind(id)
            .fetch_optional(transaction.executor())
            .await?
            .ok_or(Error::NotFound)?;

        let previous_key = record.data.storage_key.clone();
        let file = patch.apply(record.data).validate()?;

        let updated = sqlx::query_as(
            "UPDATE files SET name = $2, size = $3, added_at = $4, storage_key = $5 WHERE id = $1 RETURNING *",
        )
        .bind(id)
        .bind(&file.name)
        .bind(file.size)
        .bind(file.added_at)
        .bind(&file.storage_key)
        .fetch_one(transaction.executor())
        .await?;

        let released = transaction.repository::<File>().unkept_keys(&[&previous_key]).await?;

        transaction.commit().await?;

        Ok((updated, released))
    }

    /// Deletes the files no version holds and returns the storage keys no copy keeps.
    pub(super) async fn delete_unheld(mut self, file_ids: &[FileId]) -> Result<Vec<String>, Error> {
        if file_ids.is_empty() {
            return Ok(Vec::new());
        }

        let deleted: Vec<String> = sqlx::query_scalar(
            "DELETE FROM files WHERE id = ANY($1) \
             AND NOT EXISTS (SELECT FROM printed_piece_versions WHERE file_id = files.id) RETURNING storage_key",
        )
        .bind(file_ids)
        .fetch_all(self.executor())
        .await?;

        let keys: Vec<&str> = deleted.iter().map(String::as_str).collect();

        self.unkept_keys(&keys).await
    }

    /// The storage keys of `files` that no stored file keeps any more, once each.
    pub async fn unkept_contents(self, files: &[Record<File>]) -> Result<Vec<String>, Error> {
        let keys: Vec<&str> = files.iter().map(|file| file.storage_key.as_str()).collect();

        self.unkept_keys(&keys).await
    }

    async fn unkept_keys(mut self, keys: &[&str]) -> Result<Vec<String>, Error> {
        if keys.is_empty() {
            return Ok(Vec::new());
        }

        let unkept = sqlx::query_scalar(
            "SELECT DISTINCT storage_key FROM unnest($1::text[]) AS storage_key \
             WHERE NOT EXISTS (SELECT FROM files WHERE files.storage_key = storage_key.storage_key)",
        )
        .bind(keys)
        .fetch_all(self.executor())
        .await?;

        Ok(unkept)
    }
}
