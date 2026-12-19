//! Files, such as the 3MF models of printed pieces: their metadata in the database and their content in the
//! storage.

use std::collections::HashMap;

use acebau_database::{
    Connection, Database, Error, Record,
    models::{
        File, FileField, FileId, FilePatch, FileType, NewProductVersion, ProductVariant, ProductVariantFilter,
        ProductVersion, ProductVersionFile, ProductVersionFileFilter,
    },
    types::FileName,
    views::FileListing,
};
use acebau_storage::{Error as StorageError, Storage, StorageKey};
use acebau_unit::{DataSize, Decimal};
use time::OffsetDateTime;

use crate::{
    FilesConfig,
    multipart::{Multipart, MultipartOptions, ReceivedFile},
    response::ErrorResponse,
};

type FileRecord = Record<File>;

/// The files the API keeps, with how it receives them.
#[derive(Clone)]
pub struct Files {
    database: Database,
    storage: Storage,
    multipart: MultipartOptions,
}

/// A library entry, including whether another available upload has the same contents.
#[derive(serde::Serialize, utoipa::ToSchema)]
pub struct LibraryEntry {
    #[serde(flatten)]
    listing: FileListing,
    missing_content: bool,
    duplicate: bool,
}

/// File metadata, including whether the content is still available.
#[derive(serde::Serialize, utoipa::ToSchema)]
pub struct FileDetail {
    #[serde(flatten)]
    file: FileRecord,
    missing_content: bool,
}

impl Files {
    /// The files whose metadata `database` holds, kept and received as `config` says. Fails when the storage
    /// cannot be opened.
    pub fn open(database: Database, config: &FilesConfig) -> Result<Self, StorageError> {
        Ok(Self {
            database,
            storage: Storage::open(&config.storage_dir)?,
            multipart: MultipartOptions {
                limit: config.max_file_size,
            },
        })
    }

    /// Receives the file sent in `form` into the storage, without saving it yet. Fails as
    /// [`Multipart::receive`] does.
    pub async fn receive(&self, form: Multipart) -> Result<ReceivedFile, ErrorResponse> {
        form.receive(&self.storage, self.multipart).await
    }

    /// The largest file accepted by the API in bytes.
    pub fn max_file_bytes(&self) -> usize {
        self.multipart.max_file_bytes()
    }

    /// The largest encoded JSON file body, including framing.
    pub fn json_file_body_limit(&self) -> usize {
        FilesConfig::json_file_body_limit(self.multipart.limit)
    }

    /// Receives decoded file content. Fails when it exceeds the file limit or storage is unavailable.
    pub async fn receive_bytes(&self, name: FileName, bytes: &[u8]) -> Result<ReceivedFile, ErrorResponse> {
        if bytes.len() > self.max_file_bytes() {
            return Err(ErrorResponse::file_too_large());
        }

        let mut content = self.storage.upload()?;
        content.write(bytes).await?;

        Ok(ReceivedFile { name, content })
    }

    /// Saves `file` as a new file.
    pub async fn create(
        &mut self,
        file: ReceivedFile,
        file_type: Option<FileType>,
    ) -> Result<Record<File>, ErrorResponse> {
        let key = StorageKey::generate();
        let extension = file.name.extension();

        let new = File {
            file_type: file_type.unwrap_or_else(|| FileType::from_extension(extension.as_deref())),
            extension,
            content_hash: Some(file.content.digest()),
            name: file.name,
            size: DataSize::from_bytes(Decimal::from(file.content.size())),
            added_at: OffsetDateTime::now_utc(),
            storage_key: key.to_string(),
        };

        let mut transaction = self.database.begin().await?;
        let record = transaction.repository::<File>().insert(&new).await?;

        self.storage.keep(file.content, &key).await?;
        transaction.commit().await?;

        Ok(record)
    }

    /// Edits an available file's library metadata without changing its content.
    pub async fn patch(&mut self, id: FileId, patch: FilePatch) -> Result<Record<File>, ErrorResponse> {
        let mut transaction = self.database.begin().await?;
        let file = transaction.repository::<File>().lock(id).await?;

        if Self::content(&self.storage, &file).await?.is_none() {
            return Err(ErrorResponse::not_found());
        }

        let record = transaction.repository::<File>().patch(id, patch).await?;

        transaction.commit().await?;

        Ok(record)
    }

    /// Removes the content before its last library entry. A missing content does not prevent deletion.
    pub async fn delete(&mut self, id: FileId) -> Result<(), ErrorResponse> {
        let mut transaction = self.database.begin().await?;
        let owners = transaction.repository::<File>().content_owners(id).await?;
        let file = owners.iter().find(|file| file.id == id).ok_or(Error::NotFound)?;

        if owners.len() == 1 {
            self.storage.delete(&file.storage_key.parse()?).await?;
        }

        transaction.repository::<File>().delete(id).await?;
        transaction.commit().await?;

        Ok(())
    }

    async fn content(storage: &Storage, file: &File) -> Result<Option<tokio::fs::File>, ErrorResponse> {
        match storage.read(&file.storage_key.parse()?).await {
            Ok(content) => Ok(Some(content)),
            Err(StorageError::NotFound(_)) => Ok(None),
            Err(error) => Err(error.into()),
        }
    }

    /// Checks that a newly selected file has content compatible with its field.
    pub async fn check_selection(
        &self,
        transaction: &mut impl Connection,
        id: Option<FileId>,
        field: FileField,
    ) -> Result<(), ErrorResponse> {
        let Some(id) = id else {
            return Ok(());
        };

        let file = transaction.repository::<File>().for_reference(id).await?;

        self.require_content(&file).await?;

        if !field.accepts(&file) {
            return Err(ErrorResponse::invalid_input());
        }

        Ok(())
    }

    /// Checks the content inherited by a new product version before its creation commits.
    pub async fn check_version_copy(
        &self,
        transaction: &mut impl Connection,
        version: &Record<ProductVersion>,
        new: &NewProductVersion,
    ) -> Result<(), ErrorResponse> {
        let mut ids = Vec::new();

        if new.copy_files {
            let attachments = transaction
                .repository::<ProductVersionFile>()
                .find(ProductVersionFileFilter::from_product_version(version.id))
                .await?;

            ids.extend(version.model_file_id);
            ids.extend(attachments.iter().map(|link| link.file_id));
        }

        if new.copy_variants {
            let variants = transaction
                .repository::<ProductVariant>()
                .find(ProductVariantFilter::from_product_version(version.id))
                .await?;

            ids.extend(variants.iter().filter_map(|variant| variant.photo_file_id));
        }

        if !ids.is_empty() {
            for file in transaction.repository::<File>().fetch_many(&ids).await? {
                self.require_content(&file).await?;
            }
        }

        Ok(())
    }

    /// An inherited or selected reference is valid only while its content is available.
    async fn require_content(&self, file: &File) -> Result<(), ErrorResponse> {
        if Self::content(&self.storage, file).await?.is_none() {
            return Err(ErrorResponse::unknown_reference());
        }

        Ok(())
    }

    /// Library metadata for each upload, by name, limited to available compatible files when `field` is given.
    pub async fn list(&mut self, field: Option<FileField>) -> Result<Vec<LibraryEntry>, ErrorResponse> {
        let listings = self.database.view::<FileListing>().fetch_all().await?;
        let mut entries: Vec<LibraryEntry> = Vec::with_capacity(listings.len());
        let mut hashes = HashMap::<Vec<u8>, usize>::new();

        for mut listing in listings {
            let content = Self::content(&self.storage, &listing.file).await?;
            let missing_content = content.is_none();
            let mut duplicate = false;

            if let Some(content) = content {
                let hash = match listing.file.data.content_hash.take() {
                    Some(hash) => hash,
                    None => {
                        let hash = Storage::digest(content).await?;

                        self.database
                            .repository::<File>()
                            .remember_digest(listing.file.id, &hash)
                            .await?;

                        hash
                    }
                };

                if let Some(previous) = hashes.insert(hash, entries.len()) {
                    entries[previous].duplicate = true;
                    duplicate = true;
                }
            }

            entries.push(LibraryEntry {
                listing,
                missing_content,
                duplicate,
            });
        }

        if let Some(field) = field {
            entries.retain(|entry| !entry.missing_content && field.accepts(&entry.listing.file));
        }

        Ok(entries)
    }

    /// The file `id`. Fails with not found when it does not exist.
    pub async fn get(&mut self, id: FileId) -> Result<FileDetail, ErrorResponse> {
        let file = self.database.repository::<File>().fetch_by_id(id).await?;
        let missing_content = Self::content(&self.storage, &file).await?.is_none();

        Ok(FileDetail { file, missing_content })
    }

    /// The file `id` with its content. Fails with not found when the file does not exist.
    pub async fn read(&mut self, id: FileId) -> Result<(Record<File>, tokio::fs::File), ErrorResponse> {
        let file = self.database.repository::<File>().fetch_by_id(id).await?;

        let content = Self::content(&self.storage, &file)
            .await?
            .ok_or_else(ErrorResponse::not_found)?;

        Ok((file, content))
    }
}
