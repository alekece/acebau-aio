//! Files, such as the 3MF models of printed pieces: their metadata in the database and their content in the
//! storage.

use acebau_database::{
    Connection, Database, Entity, Record,
    models::{File, FileId, FilePatch},
};
use acebau_storage::{Error as StorageError, Storage, StorageKey};
use acebau_unit::{DataSize, Decimal};
use time::OffsetDateTime;

use crate::{
    FilesConfig,
    multipart::{Multipart, MultipartOptions, ReceivedFile},
    response::ErrorResponse,
};

/// The files the API keeps, with how it receives them.
#[derive(Clone)]
pub struct Files {
    database: Database,
    storage: Storage,
    multipart: MultipartOptions,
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

    /// Saves `file` as a new file.
    pub async fn create(&mut self, file: ReceivedFile) -> Result<Record<File>, ErrorResponse> {
        let key = StorageKey::generate();
        let new = File {
            name: file.name,
            size: DataSize::from_bytes(Decimal::from(file.content.size())),
            added_at: OffsetDateTime::now_utc(),
            storage_key: key.to_string(),
        }
        .validate(&false)?;

        let mut transaction = self.database.begin().await?;
        let record = transaction.repository::<File>().insert(&new).await?;

        self.storage.keep(file.content, &key).await?;
        transaction.commit().await?;

        Ok(record)
    }

    /// Replaces the file `id` with `file`, then deletes the content it replaced unless a copy of the file keeps it.
    /// Fails with not found when the file does not exist.
    pub async fn replace(&mut self, id: FileId, file: ReceivedFile) -> Result<Record<File>, ErrorResponse> {
        let key = StorageKey::generate();
        let patch = FilePatch {
            name: Some(file.name),
            size: Some(DataSize::from_bytes(Decimal::from(file.content.size()))),
            added_at: Some(OffsetDateTime::now_utc()),
            storage_key: Some(key.to_string()),
        };

        let mut transaction = self.database.begin().await?;
        let (record, previous_key) = transaction
            .repository::<File>()
            .patch_with_previous_key(id, patch)
            .await?;

        self.storage.keep(file.content, &key).await?;
        transaction.commit().await?;
        self.discard_unkept(previous_key.as_slice()).await;

        Ok(record)
    }

    /// Deletes contents under the candidate keys that no committed file keeps. Call after the outermost
    /// transaction commits. If the check or a deletion fails, the affected contents stay in storage.
    pub async fn discard_unkept(&self, storage_keys: &[String]) {
        let unkept_keys = self
            .database
            .clone()
            .repository::<File>()
            .unkept_keys(storage_keys)
            .await;
        let unkept_keys = match unkept_keys {
            Ok(keys) => keys,
            Err(error) => {
                tracing::warn!(%error, "cannot check which file contents are still kept");

                return;
            }
        };

        for storage_key in unkept_keys {
            let content_deletion: Result<(), StorageError> =
                async { self.storage.delete(&storage_key.parse()?).await }.await;

            if let Err(error) = content_deletion {
                tracing::warn!(%error, "cannot delete a content no file keeps");
            }
        }
    }

    /// The file `id`. Fails with not found when it does not exist.
    pub async fn get(&mut self, id: FileId) -> Result<Record<File>, ErrorResponse> {
        Ok(self.database.repository::<File>().fetch_by_id(id).await?)
    }

    /// The file `id` with its content. Fails with not found when the file does not exist.
    pub async fn read(&mut self, id: FileId) -> Result<(Record<File>, tokio::fs::File), ErrorResponse> {
        let file = self.get(id).await?;
        let content = self.storage.read(&file.data.storage_key.parse()?).await?;

        Ok((file, content))
    }
}
