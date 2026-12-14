//! Files, such as the 3MF models of printed pieces: their metadata in the database and their content in the
//! storage.

use std::time::Duration;

use acebau_database::{
    Connection, Database, Entity, Error as DatabaseError, Record,
    models::{File, FileId, FilePatch},
};
use acebau_storage::{Error as StorageError, Storage, StorageKey};
use acebau_unit::{DataSize, Decimal};
use thiserror::Error as ThisError;
use time::OffsetDateTime;
use tokio::sync::mpsc;

use crate::{
    FilesConfig,
    multipart::{Multipart, MultipartOptions, ReceivedFile},
    response::ErrorResponse,
};

/// A cleanup of the orphaned files that failed; the orphans it left wait for the next one.
#[derive(Debug, ThisError)]
pub enum CleanupError {
    #[error("cannot delete the files nothing holds")]
    UnheldFiles(#[source] DatabaseError),
    #[error("cannot list the stored contents")]
    StoredContents(#[source] StorageError),
}

/// The files the API keeps, with how it receives them.
#[derive(Clone)]
pub struct Files {
    database: Database,
    storage: Storage,
    multipart: MultipartOptions,
    orphan_retention: Duration,
    /// Wakes the background cleanup, holding at most one wake-up.
    cleanup: mpsc::Sender<()>,
}

impl Files {
    /// The files whose metadata `database` holds, kept and received as `config` says, without a background
    /// cleanup. Fails when the storage cannot be opened.
    pub fn open(database: Database, config: &FilesConfig) -> Result<Self, StorageError> {
        Ok(Self {
            database,
            storage: Storage::open(&config.storage_dir)?,
            multipart: MultipartOptions {
                limit: config.max_file_size,
            },
            orphan_retention: *config.orphan_retention,
            cleanup: mpsc::channel(1).0,
        })
    }

    /// These files, whose orphans are deleted in the background as [`Files::delete_orphans`] does: once now, then
    /// after each file received. Wake-ups during a deletion make one more at most. The cleanup stops once every
    /// clone of these files is dropped.
    pub fn with_orphan_cleanup(self) -> Self {
        let (cleanup, woken) = mpsc::channel(1);

        // A clone without the wake-up sender, so the cleanup does not keep itself running.
        tokio::spawn(self.clone().clean_up(woken));

        let files = Self { cleanup, ..self };

        files.wake_cleanup();

        files
    }

    /// Deletes the orphaned files older than the retention period: the files nothing holds, then the stored
    /// contents no file keeps. Fails with [`CleanupError`] when the files nothing holds cannot be deleted or the
    /// storage cannot be listed; a content that cannot be deleted stays until the next cleanup.
    pub async fn delete_orphans(&mut self) -> Result<(), CleanupError> {
        let cutoff = OffsetDateTime::now_utc() - self.orphan_retention;

        self.database
            .repository::<File>()
            .delete_unheld_added_before(cutoff)
            .await
            .map_err(CleanupError::UnheldFiles)?;

        let storage_keys: Vec<String> = self
            .storage
            .keys_written_before(cutoff.into())
            .await
            .map_err(CleanupError::StoredContents)?
            .into_iter()
            .map(String::from)
            .collect();

        self.discard_unkept(&storage_keys).await;

        Ok(())
    }

    /// Deletes the orphaned files each time `woken` receives a wake-up, until every sender is dropped. A failed
    /// cleanup is logged and waits for the next wake-up.
    async fn clean_up(mut self, mut woken: mpsc::Receiver<()>) {
        while woken.recv().await.is_some() {
            if let Err(error) = self.delete_orphans().await {
                tracing::error!(
                    error = &error as &dyn std::error::Error,
                    "cannot delete the orphaned files"
                );
            }
        }
    }

    /// Asks the background cleanup for one more deletion of the orphaned files.
    fn wake_cleanup(&self) {
        // Full when a wake-up already waits, closed without a background cleanup: both leave nothing to do.
        let _ = self.cleanup.try_send(());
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
        let record = transaction.repository::<File>().insert(&new).await?;

        self.storage.keep(file.content, &key).await?;
        transaction.commit().await?;
        self.wake_cleanup();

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
            .update_with_previous_key(id, patch)
            .await?;

        self.storage.keep(file.content, &key).await?;
        transaction.commit().await?;
        self.wake_cleanup();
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

#[cfg(test)]
mod tests {
    use std::{fs, path::Path, time::SystemTime};

    use acebau_database::types::FileName;
    use axum::http::StatusCode;
    use serde_json::json;
    use sqlx::PgPool;
    use tempfile::TempDir;

    use super::*;
    use crate::testing::TestApp;

    /// Longer than the retention period of the tests' files.
    const AGE: Duration = Duration::from_secs(2 * 3600);

    /// The files whose metadata `pool`'s database holds and whose content `storage_dir` keeps, with a retention
    /// period of 1 h.
    fn files(pool: PgPool, storage_dir: &Path) -> Files {
        Files::open(
            Database::from(pool),
            &FilesConfig {
                storage_dir: storage_dir.to_owned(),
                max_file_size: "1 KiB".parse().unwrap(),
                orphan_retention: "1 h".parse().unwrap(),
            },
        )
        .unwrap()
    }

    /// Uploads a file named `name` to `app`, checking it is received, and returns its identifier.
    async fn upload(app: &TestApp, name: &str) -> i64 {
        let (status, file) = app.upload("POST", "/api/files", name, b"model").await;

        assert_eq!(status, StatusCode::CREATED, "{file}");

        file["id"].as_i64().unwrap()
    }

    /// Makes the file `id` of `app` older than the retention period, and returns its storage key.
    async fn age(app: &TestApp, pool: &PgPool, id: i64) -> String {
        let storage_key: String =
            sqlx::query_scalar("UPDATE files SET added_at = added_at - $2 WHERE id = $1 RETURNING storage_key")
                .bind(id)
                .bind(AGE)
                .fetch_one(pool)
                .await
                .unwrap();

        age_content(app, &storage_key);

        storage_key
    }

    /// Makes the content `storage_key` of `app` older than the retention period.
    fn age_content(app: &TestApp, storage_key: &str) {
        fs::File::options()
            .write(true)
            .open(app.storage_dir().join(storage_key))
            .unwrap()
            .set_modified(SystemTime::now() - AGE)
            .unwrap();
    }

    /// Keeps in the storage of `app` a content no file keeps, and returns its key.
    fn keep_unkept(app: &TestApp) -> String {
        let storage_key = StorageKey::generate().to_string();

        fs::write(app.storage_dir().join(&storage_key), b"model").unwrap();

        storage_key
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn a_cleanup_deletes_only_the_orphans_older_than_the_retention_period(pool: PgPool) {
        let app = TestApp::new(pool.clone());
        let held = upload(&app, "piece-a.3mf").await;
        let (status, piece) = app
            .json(
                "POST",
                "/api/printed-pieces",
                &json!({ "reference": "PIECE-A", "file_id": held }),
            )
            .await;

        assert_eq!(status, StatusCode::CREATED, "{piece}");

        let aged = upload(&app, "piece-b.3mf").await;
        let young = upload(&app, "piece-c.3mf").await;
        let held_key = age(&app, &pool, held).await;
        let aged_key = age(&app, &pool, aged).await;
        let aged_content = keep_unkept(&app);
        let young_content = keep_unkept(&app);

        age_content(&app, &aged_content);
        files(pool, app.storage_dir()).delete_orphans().await.unwrap();

        assert_eq!(app.get(&format!("/api/files/{aged}")).await.0, StatusCode::NOT_FOUND);

        for id in [held, young] {
            let (status, _, content) = app.download(&format!("/api/files/{id}/content")).await;

            assert_eq!((status, content.as_slice()), (StatusCode::OK, b"model".as_slice()));
        }

        assert!(app.storage_dir().join(held_key).exists());
        assert!(!app.storage_dir().join(aged_key).exists());
        assert!(!app.storage_dir().join(aged_content).exists());
        assert!(app.storage_dir().join(young_content).exists());
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn files_received_together_wake_the_cleanup_once(pool: PgPool) {
        let storage_dir = TempDir::new().unwrap();
        let (cleanup, mut woken) = mpsc::channel(1);
        let mut files = Files {
            cleanup,
            ..files(pool, storage_dir.path())
        };

        for name in ["piece-a.3mf", "piece-b.3mf", "piece-c.3mf"] {
            let mut content = files.storage.upload().unwrap();

            content.write(b"model").await.unwrap();
            files
                .create(ReceivedFile {
                    name: FileName::new(name).unwrap(),
                    content,
                })
                .await
                .unwrap();
        }

        assert!(woken.try_recv().is_ok());
        assert!(woken.try_recv().is_err());
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn a_failed_cleanup_leaves_the_background_cleanup_running(pool: PgPool) {
        let storage_dir = TempDir::new().unwrap();
        let files = files(pool, storage_dir.path());

        fs::remove_dir(storage_dir.path()).unwrap();

        assert!(matches!(
            files.clone().delete_orphans().await,
            Err(CleanupError::StoredContents(_))
        ));

        let (wake, woken) = mpsc::channel(1);
        let cleanup = tokio::spawn(files.clean_up(woken));

        wake.send(()).await.unwrap();
        wake.send(()).await.unwrap();
        // Sent only once the cleanup took the previous wake-up, after its first cleanup failed.
        wake.send(()).await.unwrap();
        drop(wake);
        cleanup.await.unwrap();
    }
}
