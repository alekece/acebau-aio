//! Files, such as the 3MF models of printed pieces: their metadata and the key their content is kept under.

use std::num::NonZeroUsize;

use acebau_unit::DataSize;
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use struct_patch::Patch;
use time::OffsetDateTime;

use crate::{
    Apply, Connection, Database, Entity, Error, Executor, Handle, Identity, ReadOnlyRepository, Record, Repository,
    SqlCompat, Transaction, Validated, handle::AsRepository, models::ProductVersionError, types::FileName,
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

impl File {
    /// Whether it is a 3D model, a 3MF, STEP or STL file, as its name's extension tells.
    pub fn is_3d_model(&self) -> bool {
        let name = self.name.as_str().to_lowercase();

        [".3mf", ".step", ".stp", ".stl"]
            .iter()
            .any(|extension| name.ends_with(extension))
    }
}

impl Identity for File {
    type Id = FileId;
}

impl Entity for File {
    type Context = bool;
    type New = Validated<Self>;
    type Effect = Option<String>;
    fn validate(self, used_as_model: &Self::Context) -> Result<Validated<Self>, Error> {
        if *used_as_model && !self.is_3d_model() {
            return Err(ProductVersionError::InvalidModel.into());
        }
        Ok(Validated::new(self))
    }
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

impl Apply for File {
    type Patch = FilePatch;

    async fn apply(self, patch: Self::Patch, _: &mut Transaction<'_>) -> Result<Self, Error> {
        let mut row = self;
        struct_patch::Patch::apply(&mut row, patch);
        Ok(row)
    }
}

impl<C: Connection> Repository<File> for C {
    async fn context(&mut self, row: &File, stored: Option<&Record<File>>) -> Result<bool, Error> {
        let Some(stored) = stored.filter(|_| !row.is_3d_model()) else {
            return Ok(false);
        };
        Ok(
            sqlx::query_scalar("SELECT EXISTS (SELECT FROM product_versions WHERE model_file_id = $1)")
                .bind(stored.id)
                .fetch_one(self.executor())
                .await?,
        )
    }

    async fn lock(&mut self, id: FileId) -> Result<File, Error> {
        sqlx::query_as("SELECT * FROM files WHERE id = $1 FOR UPDATE")
            .bind(id)
            .fetch_optional(self.executor())
            .await?
            .ok_or(Error::NotFound)
    }

    async fn insert(&mut self, row: Validated<File>) -> Result<Record<File>, Error> {
        let mut transaction = self.begin().await?;
        let row = Repository::<File>::validate_row(&mut transaction, row.into_inner(), None).await?;
        let record =
            sqlx::query_as("INSERT INTO files (name, size, added_at, storage_key) VALUES ($1, $2, $3, $4) RETURNING *")
                .bind(&row.name)
                .bind(row.size)
                .bind(row.added_at)
                .bind(&row.storage_key)
                .fetch_one(transaction.executor())
                .await?;

        transaction.commit().await?;

        Ok(record)
    }

    async fn update(&mut self, id: FileId, row: Validated<File>) -> Result<(Record<File>, Option<String>), Error> {
        let mut transaction = self.begin().await?;
        let old = Record {
            id,
            data: Repository::<File>::lock(&mut transaction, id).await?,
        };
        let row = Repository::<File>::validate_row(&mut transaction, row.into_inner(), Some(&old)).await?;
        let previous_key = (row.storage_key != old.storage_key).then_some(old.data.storage_key);
        let updated = sqlx::query_as(
            "UPDATE files SET name = $2, size = $3, added_at = $4, storage_key = $5 WHERE id = $1 RETURNING *",
        )
        .bind(id)
        .bind(&row.name)
        .bind(row.size)
        .bind(row.added_at)
        .bind(&row.storage_key)
        .fetch_one(transaction.executor())
        .await?;

        transaction.commit().await?;

        Ok((updated, previous_key))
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

    /// Changes the file as [`Repository::patch`] does, failing with [`ProductVersionError::InvalidModel`] when it
    /// would no longer be a 3D model while a product version holds it as its model, and returns its previous storage
    /// key when the key changes.
    /// After the outermost transaction commits, check whether any file still keeps that key before discarding it.
    pub async fn patch_with_previous_key(
        mut self,
        id: FileId,
        patch: FilePatch,
    ) -> Result<(Record<File>, Option<String>), Error> {
        let mut transaction = self.begin().await?;

        let result = Repository::<File>::patch(&mut transaction, id, patch).await?;
        transaction.commit().await?;
        Ok(result)
    }

    /// Deletes the files that no version of a printed piece or of a product, nor any variant, holds and returns their
    /// storage keys.
    pub(super) async fn delete_unheld(mut self, file_ids: &[FileId]) -> Result<Vec<String>, Error> {
        if file_ids.is_empty() {
            return Ok(Vec::new());
        }

        let deleted = sqlx::query_scalar(
            "DELETE FROM files WHERE id = ANY($1) \
             AND NOT EXISTS (SELECT FROM printed_piece_versions WHERE file_id = files.id) \
             AND NOT EXISTS (SELECT FROM product_versions WHERE model_file_id = files.id) \
             AND NOT EXISTS (SELECT FROM product_version_files WHERE file_id = files.id) \
             AND NOT EXISTS (SELECT FROM product_variants WHERE photo_file_id = files.id) RETURNING storage_key",
        )
        .bind(file_ids)
        .fetch_all(self.executor())
        .await?;

        Ok(deleted)
    }
}

impl Handle<'_, Database, File, AsRepository> {
    /// The candidate storage keys that no committed file keeps, once each.
    /// Call after committing the transaction that removed or replaced their references.
    pub async fn unkept_keys(mut self, keys: &[String]) -> Result<Vec<String>, Error> {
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

#[cfg(test)]
mod tests {
    use sqlx::PgPool;

    use super::*;
    use crate::{
        Database,
        testing::{assert_repository_contract, validated},
    };

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn follows_the_repository_contract(pool: PgPool) {
        let files = ["tmp", "base", "arm"].map(|label| {
            validated(File {
                name: FileName::new(label).unwrap(),
                storage_key: label.to_owned(),
                size: DataSize::from_bytes(12),
                added_at: OffsetDateTime::UNIX_EPOCH,
            })
        });

        assert_repository_contract::<File, _, _>(
            &mut Database::from(pool),
            files,
            Clone::clone,
            || FilePatch {
                size: Some(DataSize::from_bytes(42)),
                ..Default::default()
            },
            |row| row.size = DataSize::from_bytes(42),
            |row| &row.name,
        )
        .await;
    }
}
