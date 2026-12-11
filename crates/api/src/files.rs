//! Files, such as the 3MF models of printed pieces: their metadata in the database and their content in the
//! storage.

use acebau_database::{
    Database, ReadOnlyRepository, Record,
    models::{File, FileId, FileRepository},
};
use acebau_storage::{Storage, StorageKey};
use acebau_unit::{DataSize, Decimal};

use crate::{
    FilesConfig,
    multipart::{Multipart, MultipartOptions, ReceivedFile},
    response::ErrorResponse,
};

/// The files the API keeps, with how it receives them.
#[derive(Clone)]
pub(crate) struct Files {
    database: Database,
    storage: Storage,
    multipart: MultipartOptions,
}

impl Files {
    /// The files whose metadata `database` holds, kept and received as `config` says. Fails when the storage
    /// cannot be opened.
    pub(crate) fn open(database: Database, config: &FilesConfig) -> Result<Self, acebau_storage::StorageError> {
        Ok(Self {
            database,
            storage: Storage::open(&config.storage_dir)?,
            multipart: MultipartOptions {
                limit: *config.max_file_size,
            },
        })
    }

    /// Receives the file sent in `form` into the storage, without saving it yet. Fails as
    /// [`Multipart::receive`] does.
    pub(crate) async fn receive(&self, form: Multipart) -> Result<ReceivedFile, ErrorResponse> {
        form.receive(&self.storage, self.multipart).await
    }

    /// Saves `received` as a new file.
    pub(crate) async fn create(&mut self, received: ReceivedFile) -> Result<Record<File>, ErrorResponse> {
        let (size, key) = self.keep(received.content).await?;
        let saved = self.database.insert_file(&received.name, size, key.as_str()).await;

        self.discard_unsaved(saved, &key).await
    }

    /// Replaces the file `id` with `received`, then deletes the content it replaced. Fails with not found when
    /// the file does not exist.
    pub(crate) async fn replace(&mut self, id: FileId, received: ReceivedFile) -> Result<Record<File>, ErrorResponse> {
        let (size, key) = self.keep(received.content).await?;
        let saved = self.database.replace_file(id, &received.name, size, key.as_str()).await;
        let (file, replaced_key) = self.discard_unsaved(saved, &key).await?;

        // Content no file refers to only takes space: failing to delete it loses nothing.
        if let Err(error) = self.storage.delete(&replaced_key.parse()?).await {
            tracing::warn!(%error, "cannot delete replaced content");
        }

        Ok(file)
    }

    /// The file `id` with its content. Fails with not found when the file does not exist.
    pub(crate) async fn read(&mut self, id: FileId) -> Result<(Record<File>, tokio::fs::File), ErrorResponse> {
        let file = ReadOnlyRepository::<File>::fetch_by_id(&mut self.database, id).await?;
        let content = self.storage.read(&file.data.storage_key.parse()?).await?;

        Ok((file, content))
    }

    /// Keeps `content` in the storage, returning its size and key.
    async fn keep(&self, content: acebau_storage::Upload) -> Result<(DataSize, StorageKey), ErrorResponse> {
        let size = DataSize::from_bytes(Decimal::from(content.size()));

        Ok((size, self.storage.keep(content).await?))
    }

    /// `saved` as is, after deleting the content kept under `key` when its metadata was not saved.
    async fn discard_unsaved<T>(
        &self,
        saved: Result<T, acebau_database::Error>,
        key: &StorageKey,
    ) -> Result<T, ErrorResponse> {
        if saved.is_err()
            && let Err(error) = self.storage.delete(key).await
        {
            tracing::warn!(%error, "cannot delete unsaved content");
        }

        Ok(saved?)
    }
}
