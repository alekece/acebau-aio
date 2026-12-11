//! Files, such as the 3MF models of printed pieces: their metadata in the database and their content in the
//! storage.

use std::pin::Pin;

use acebau_database::{
    Database, Entity, Error as DatabaseError, Executor, ReadOnlyRepository, Record, Repository, Transaction,
    models::{File, FileId, FilePatch},
};
use acebau_storage::{Storage, StorageKey};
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
    pub fn open(database: Database, config: &FilesConfig) -> Result<Self, acebau_storage::Error> {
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
        .validate()?;

        let mut transaction = self.database.begin().await?;
        let record = insert::<File>(&mut transaction, &new).await?;

        self.storage.keep(file.content, &key).await?;
        transaction.commit().await?;

        Ok(record)
    }

    /// Replaces the file `id` with `file`, then deletes the content it replaced. Fails with not found when the
    /// file does not exist.
    pub async fn replace(&mut self, id: FileId, file: ReceivedFile) -> Result<Record<File>, ErrorResponse> {
        let key = StorageKey::generate();
        let patch = FilePatch {
            name: Some(file.name),
            size: Some(DataSize::from_bytes(Decimal::from(file.content.size()))),
            added_at: Some(OffsetDateTime::now_utc()),
            storage_key: Some(key.to_string()),
        };

        let mut transaction = self.database.begin().await?;
        let old_key = fetch_by_id::<File>(&mut transaction, id).await?.data.storage_key;
        let record = update::<File>(&mut transaction, id, patch).await?;

        self.storage.keep(file.content, &key).await?;
        transaction.commit().await?;

        if let Err(error) = self.storage.delete(&old_key.parse()?).await {
            tracing::warn!(%error, "cannot delete replaced content");
        }

        Ok(record)
    }

    /// The file `id`. Fails with not found when it does not exist.
    pub async fn get(&mut self, id: FileId) -> Result<Record<File>, ErrorResponse> {
        Ok(ReadOnlyRepository::<File>::fetch_by_id(&mut self.database, id).await?)
    }

    /// The file `id` with its content. Fails with not found when the file does not exist.
    pub async fn read(&mut self, id: FileId) -> Result<(Record<File>, tokio::fs::File), ErrorResponse> {
        let file = self.get(id).await?;
        let content = self.storage.read(&file.data.storage_key.parse()?).await?;

        Ok((file, content))
    }
}

// The repository calls on a transaction, boxed where the entity is generic: rustc cannot prove their futures
// `Send` inside a handler once the entity is concrete, as it requires the transaction to be `'static`.
type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = Result<T, DatabaseError>> + Send + 'a>>;

fn insert<'a, E: Entity + 'a>(transaction: &'a mut Transaction<'_>, new: &'a E::New) -> BoxFuture<'a, Record<E>>
where
    E::New: Sync,
    for<'u> Transaction<'u>: Repository<E>,
{
    Box::pin(Repository::<E>::insert(transaction, new))
}

fn fetch_by_id<'a, E: Entity + 'a>(transaction: &'a mut Transaction<'_>, id: E::Id) -> BoxFuture<'a, Record<E>>
where
    for<'u> Transaction<'u>: Repository<E>,
{
    Box::pin(ReadOnlyRepository::<E>::fetch_by_id(transaction, id))
}

fn update<'a, E: Entity + 'a>(
    transaction: &'a mut Transaction<'_>,
    id: E::Id,
    patch: E::Patch,
) -> BoxFuture<'a, Record<E>>
where
    for<'u> Transaction<'u>: Repository<E>,
{
    Box::pin(Repository::<E>::update(transaction, id, patch))
}
