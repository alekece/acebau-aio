//! Files, such as the 3MF models of printed pieces: their metadata and the key their content is kept under.

use std::num::NonZeroUsize;

use acebau_unit::DataSize;
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use struct_patch::Patch;
use time::OffsetDateTime;

use crate::{
    Connection, Entity, Error, Handle, Identity, ReadOnlyRepository, Record, Repository, SqlCompat, Validated,
    handle::AsRepository, types::FileName,
};

/// The identifier of a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, sqlx::Type)]
#[sqlx(transparent)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(transparent))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct FileId(pub i64);

/// A library classification independent of the field using the file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, sqlx::Type)]
#[sqlx(type_name = "file_type", rename_all = "lowercase")]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "lowercase"))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub enum FileType {
    Model,
    Image,
    File,
}

impl FileType {
    /// The default classification when importing outside a typed field.
    pub fn from_extension(extension: Option<&str>) -> Self {
        match extension {
            Some("3mf" | "stl" | "step" | "stp") => Self::Model,
            Some("png" | "jpg" | "jpeg" | "gif" | "webp" | "svg" | "bmp" | "tif" | "tiff" | "avif" | "heic") => {
                Self::Image
            }
            _ => Self::File,
        }
    }
}

/// The role for which a library file is selected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "snake_case"))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub enum FileField {
    PrintedModel,
    AssembledModel,
    Photo,
    Attachment,
}

impl FileField {
    /// Whether a file's original format fits this field.
    pub fn accepts(self, file: &File) -> bool {
        let extension = file.extension.as_deref();

        match self {
            Self::PrintedModel => extension == Some("3mf"),
            Self::AssembledModel => file.is_3d_model(),
            Self::Photo => FileType::from_extension(extension) == FileType::Image,
            Self::Attachment => true,
        }
    }
}

/// A file, such as a piece's 3MF model, as last received.
#[derive(Debug, Clone, PartialEq, Eq, Patch, sqlx::FromRow)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
#[patch(attribute(derive(Debug, Default)))]
#[cfg_attr(feature = "serde", patch(attribute(derive(Deserialize))))]
#[cfg_attr(feature = "serde", patch(attribute(serde(deny_unknown_fields))))]
#[cfg_attr(feature = "utoipa", patch(attribute(derive(utoipa::ToSchema))))]
pub struct File {
    /// Its library and download name.
    #[patch(attribute(cfg_attr(
        feature = "serde",
        serde(default, deserialize_with = "::serde_with::rust::unwrap_or_skip::deserialize")
    )))]
    #[patch(attribute(cfg_attr(feature = "utoipa", schema(nullable = false))))]
    pub name: FileName,
    #[patch(attribute(cfg_attr(
        feature = "serde",
        serde(default, deserialize_with = "::serde_with::rust::unwrap_or_skip::deserialize")
    )))]
    #[patch(attribute(cfg_attr(feature = "utoipa", schema(nullable = false))))]
    pub file_type: FileType,
    /// The original format's lower-case extension, independent of the editable name and classification.
    #[patch(skip)]
    pub extension: Option<String>,
    #[patch(skip)]
    #[cfg_attr(feature = "serde", serde(skip))]
    #[cfg_attr(feature = "utoipa", schema(ignore))]
    pub content_hash: Option<Vec<u8>>,
    /// The size of its content.
    #[patch(skip)]
    pub size: DataSize,
    /// When its content was received, as an RFC 3339 date and time.
    #[cfg_attr(feature = "serde", serde(serialize_with = "time::serde::rfc3339::serialize"))]
    #[patch(skip)]
    pub added_at: OffsetDateTime,
    /// The key the storage keeps its content under.
    #[cfg_attr(feature = "serde", serde(skip))]
    #[cfg_attr(feature = "utoipa", schema(ignore))]
    #[patch(skip)]
    pub storage_key: String,
}

impl File {
    /// Whether its original format is 3MF, STEP or STL, regardless of its library name and classification.
    pub fn is_3d_model(&self) -> bool {
        FileType::from_extension(self.extension.as_deref()) == FileType::Model
    }
}

impl Identity for File {
    type Id = FileId;
}

impl Entity for File {
    const TABLE: &'static str = "files";

    type Context = ();
    type New = Self;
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
    async fn insert(&mut self, new: &File) -> Result<Record<File>, Error> {
        let file = new.clone().validate(&())?;

        let record =
            sqlx::query_as("INSERT INTO files (name, size, added_at, storage_key, file_type, content_hash, extension) VALUES ($1, $2, $3, $4, $5, $6, $7) RETURNING *")
                .bind(&file.name)
                .bind(file.size)
                .bind(file.added_at)
                .bind(&file.storage_key)
                .bind(file.file_type)
                .bind(&file.content_hash)
                .bind(&file.extension)
                .fetch_one(self.executor())
                .await?;

        Ok(record)
    }

    async fn update(&mut self, id: FileId, row: Validated<File>) -> Result<Record<File>, Error> {
        sqlx::query_as("UPDATE files SET name = $2, file_type = $3 WHERE id = $1 RETURNING *")
            .bind(id)
            .bind(&row.name)
            .bind(row.file_type)
            .fetch_optional(self.executor())
            .await?
            .ok_or(Error::NotFound)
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
    /// Reads a file for a reference, preventing its deletion until the caller's transaction ends.
    /// Fails with [`Error::ForeignKeyViolation`] when the file does not exist.
    pub async fn for_reference(mut self, id: FileId) -> Result<File, Error> {
        sqlx::query_as("SELECT * FROM files WHERE id = $1 FOR KEY SHARE")
            .bind(id)
            .fetch_optional(self.executor())
            .await?
            .ok_or(Error::ForeignKeyViolation)
    }

    /// Remembers the digest of a library file imported before content hashes were recorded.
    pub async fn remember_digest(mut self, id: FileId, hash: &[u8]) -> Result<(), Error> {
        sqlx::query("UPDATE files SET content_hash = $2 WHERE id = $1 AND content_hash IS NULL")
            .bind(id)
            .bind(hash)
            .execute(self.executor())
            .await?;

        Ok(())
    }

    /// Locks all rows sharing the content of `id`, including copies predating the library.
    pub async fn content_owners(mut self, id: FileId) -> Result<Vec<Record<File>>, Error> {
        Ok(sqlx::query_as("SELECT * FROM files WHERE storage_key = (SELECT storage_key FROM files WHERE id=$1) ORDER BY id FOR UPDATE")
        .bind(id)
        .fetch_all(self.executor())
        .await?)
    }
}

#[cfg(test)]
mod tests {
    use sqlx::PgPool;

    use super::*;
    use crate::{Database, testing::assert_repository_contract};

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn follows_the_repository_contract(pool: PgPool) {
        let files = ["tmp", "base", "arm"].map(|label| {
            let file = File {
                name: FileName::new(label).unwrap(),
                file_type: FileType::File,
                extension: None,
                content_hash: None,
                storage_key: label.to_owned(),
                size: DataSize::from_bytes(12),
                added_at: OffsetDateTime::UNIX_EPOCH,
            };

            (file.clone(), file)
        });

        assert_repository_contract::<File, _, _>(
            &mut Database::from(pool),
            files,
            Clone::clone,
            || FilePatch {
                file_type: Some(FileType::Model),
                ..Default::default()
            },
            |row| row.file_type = FileType::Model,
            |row| &row.name,
        )
        .await;
    }
}
