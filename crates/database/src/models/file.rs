//! Files, such as the 3MF models of printed pieces: their metadata and the key their content is kept under.

use acebau_storage::StorageKey;
use acebau_unit::DataSize;
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use struct_patch::Patch;
use time::OffsetDateTime;

use crate::{
    Connection, Entity, Error, Handle, Identity, ReadOnlyRepository, Record, Repository, Validated,
    handle::AsRepository, models::ProductVersionError, repository::Update, types::FileName,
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
    /// Checks a new link. A missing or protected file gives [`Error::ForeignKeyViolation`], an incompatible
    /// original format gives [`Error::InvalidValue`].
    pub(super) async fn check(self, connection: &mut impl Connection, id: FileId) -> Result<(), Error> {
        let file = connection.repository::<File>().for_reference(id).await?;

        if self.accepts(&file) {
            return Ok(());
        }

        Err(match self {
            Self::AssembledModel => ProductVersionError::InvalidModel.into(),
            _ => Error::InvalidValue("the file's original format does not fit this field".into()),
        })
    }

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
    /// A protected file cannot be deleted or selected for a new use.
    #[patch(skip)]
    pub protected: bool,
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
    #[sqlx(try_from = "String")]
    pub storage_key: StorageKey,
}

impl File {
    /// Whether its original format is 3MF, STEP or STL, regardless of its library name and classification.
    pub fn is_3d_model(&self) -> bool {
        FileType::from_extension(self.extension.as_deref()) == FileType::Model
    }
}

impl Identity for File {
    type Id = FileId;

    const TABLE: &'static str = "files";
    const ORDER_BY: &'static str = "name, id";
}

impl Entity for File {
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
}

impl<C: Connection> Repository<File> for C {
    async fn insert(&mut self, new: &File) -> Result<Record<File>, Error> {
        let file = new.clone().validate(&())?;

        let record =
            sqlx::query_as("INSERT INTO files (name, size, added_at, storage_key, file_type, content_hash, extension, protected) VALUES ($1, $2, $3, $4, $5, $6, $7, $8) RETURNING *")
                .bind(&file.name)
                .bind(file.size)
                .bind(file.added_at)
                .bind(file.storage_key.as_str())
                .bind(file.file_type)
                .bind(&file.content_hash)
                .bind(&file.extension)
                .bind(file.protected)
                .fetch_one(self.executor())
                .await?;

        Ok(record)
    }

    async fn delete(&mut self, id: FileId) -> Result<(), Error> {
        let result = sqlx::query("DELETE FROM files WHERE id = $1 AND NOT protected")
            .bind(id)
            .execute(self.executor())
            .await?;

        if result.rows_affected() == 0 {
            return Err(Error::NotFound);
        }

        Ok(())
    }
}

impl<C: Connection> Update<File> for C {
    async fn update(&mut self, id: FileId, row: Validated<File>) -> Result<Record<File>, Error> {
        sqlx::query_as("UPDATE files SET name = $2, file_type = $3 WHERE id = $1 RETURNING *")
            .bind(id)
            .bind(&row.name)
            .bind(row.file_type)
            .fetch_optional(self.executor())
            .await?
            .ok_or(Error::NotFound)
    }
}

impl<C: Connection> Handle<'_, C, File, AsRepository> {
    /// A file available for a new use.
    /// Fails with [`Error::ForeignKeyViolation`] when the file is missing or protected.
    pub async fn for_reference(mut self, id: FileId) -> Result<File, Error> {
        sqlx::query_as("SELECT * FROM files WHERE id = $1 AND NOT protected FOR KEY SHARE")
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
    use sqlx::{Error as SqlError, PgPool};

    use super::*;
    use crate::{
        Database,
        models::{
            NewPrintedPieceVersion, NewProductVersion, NewProductVersionFile, PrintedPiece, PrintedPieceVersion,
            PrintedPieceVersionPatch, Product, ProductId, ProductVariant, ProductVariantId, ProductVariantPatch,
            ProductVersion, ProductVersionFile, ProductVersionFilePatch, ProductVersionId,
        },
        testing::{assert_repository_contract, file, name, piece, store_catalogue},
    };

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn printed_models_need_an_original_3mf_for_each_new_link(pool: PgPool) {
        let mut database = Database::from(pool.clone());
        let mut new = piece("Stand");

        for label in ["stand.pdf", "stand.stl"] {
            let model = database.repository::<File>().insert(&file(label)).await.unwrap();

            new.file_id = Some(model.id);

            assert!(matches!(
                database.repository::<PrintedPiece>().insert(&new).await,
                Err(Error::InvalidValue(_))
            ));
        }

        let model = database.repository::<File>().insert(&file("stand.3mf")).await.unwrap();

        new.file_id = Some(model.id);

        let stand = database.repository::<PrintedPiece>().insert(&new).await.unwrap();
        let id = stand.current_version_id;

        sqlx::query("UPDATE files SET protected = true WHERE id = $1")
            .bind(model.id)
            .execute(&pool)
            .await
            .unwrap();

        let copy = NewPrintedPieceVersion {
            copy_from: Some(id),
            copy_file: true,
            copy_description: false,
            copy_print_profiles: false,
        };

        assert!(matches!(
            database
                .repository::<PrintedPieceVersion>()
                .insert(&(stand.id, copy))
                .await,
            Err(Error::ForeignKeyViolation)
        ));
        assert_eq!(
            database.repository::<PrintedPiece>().fetch_all().await.unwrap(),
            [stand]
        );

        let edit = PrintedPieceVersionPatch {
            description: Some(Some(name("Foot"))),
            ..Default::default()
        };

        let edited = database
            .repository::<PrintedPieceVersion>()
            .patch(id, edit)
            .await
            .unwrap();

        assert_eq!(edited.file_id, Some(model.id));

        let clear = PrintedPieceVersionPatch {
            file_id: Some(None),
            ..Default::default()
        };

        assert_eq!(
            database
                .repository::<PrintedPieceVersion>()
                .patch(id, clear)
                .await
                .unwrap()
                .file_id,
            None
        );
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn a_renamed_pdf_can_be_attached_but_never_used_as_a_photo(pool: PgPool) {
        let mut database = Database::from(pool.clone());
        let catalogue = store_catalogue(&mut database).await;
        let version = ProductVersionId(catalogue.product_version);
        let variant = ProductVariantId(catalogue.product_variant);
        let pdf = File {
            name: FileName::new("desk.jpg").unwrap(),
            file_type: FileType::Image,
            ..file("notice.pdf")
        };

        let notice = database.repository::<File>().insert(&pdf).await.unwrap();
        let photo = database.repository::<File>().insert(&file("desk.jpg")).await.unwrap();

        let set_photo = |id| ProductVariantPatch {
            photo_file_id: Some(Some(id)),
            ..Default::default()
        };

        assert!(matches!(
            database
                .repository::<ProductVariant>()
                .child(version)
                .patch(variant, set_photo(notice.id))
                .await,
            Err(Error::InvalidValue(_))
        ));
        assert!(matches!(
            database
                .repository::<ProductVariant>()
                .patch(variant, set_photo(FileId(-1)))
                .await,
            Err(Error::ForeignKeyViolation)
        ));
        assert_eq!(
            database
                .repository::<ProductVariant>()
                .fetch_by_id(variant)
                .await
                .unwrap()
                .photo_file_id,
            None
        );

        database
            .repository::<ProductVariant>()
            .patch(variant, set_photo(photo.id))
            .await
            .unwrap();

        let attachment = NewProductVersionFile {
            file_id: notice.id,
            file_type: None,
        };

        let link = database
            .repository::<ProductVersionFile>()
            .insert(&(version, attachment))
            .await
            .unwrap();

        sqlx::query("UPDATE files SET protected = true")
            .execute(&pool)
            .await
            .unwrap();

        let replacement = ProductVersionFilePatch {
            file_id: Some(photo.id),
            ..Default::default()
        };

        assert!(matches!(
            database
                .repository::<ProductVersionFile>()
                .patch(link.id, replacement)
                .await,
            Err(Error::ForeignKeyViolation)
        ));
        assert_eq!(
            database
                .repository::<ProductVersionFile>()
                .fetch_by_id(link.id)
                .await
                .unwrap(),
            link
        );

        let product = database
            .repository::<Product>()
            .fetch_by_id(ProductId(catalogue.product))
            .await
            .unwrap();

        for copy_files in [false, true] {
            let copy = NewProductVersion {
                copy_files,
                copy_variants: !copy_files,
                ..Default::default()
            };

            assert!(matches!(
                database
                    .repository::<ProductVersion>()
                    .insert(&(product.id, copy))
                    .await,
                Err(Error::ForeignKeyViolation)
            ));
            assert_eq!(
                database.repository::<Product>().fetch_by_id(product.id).await.unwrap(),
                product
            );
            assert_eq!(
                database.repository::<ProductVersion>().fetch_all().await.unwrap().len(),
                1
            );
        }
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn a_malformed_storage_key_cannot_load_as_a_file(pool: PgPool) {
        sqlx::query(
            "INSERT INTO files (name, size, added_at, storage_key) VALUES ('notice.pdf', 1, now(), '../notice')",
        )
        .execute(&pool)
        .await
        .unwrap();

        let result = Database::from(pool).repository::<File>().fetch_all().await;

        assert!(matches!(result, Err(Error::Query(SqlError::ColumnDecode { index, .. })) if index == "storage_key"));
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn follows_the_repository_contract(pool: PgPool) {
        let files = ["tmp", "base", "arm"].map(|label| {
            let file = file(label);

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
