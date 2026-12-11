use std::{fs, io, path::PathBuf};

use tempfile::NamedTempFile;
use tokio::io::AsyncWriteExt;

use crate::{StorageError, StorageKey};

/// Where content is kept: a directory holding each content whole, under the key it was given.
#[derive(Debug, Clone)]
pub struct Storage {
    directory: PathBuf,
}

/// Content being received into a [`Storage`]. Dropping it discards what it received.
#[derive(Debug)]
pub struct Upload {
    size: u64,
    content: NamedTempFile,
    writer: tokio::fs::File,
}

impl Storage {
    /// The storage in `directory`, created when missing. Fails with [`StorageError::Open`] when it cannot be
    /// created.
    pub fn open(directory: impl Into<PathBuf>) -> Result<Self, StorageError> {
        let directory = directory.into();

        fs::create_dir_all(&directory).map_err(|source| StorageError::Open {
            path: directory.clone(),
            source,
        })?;

        Ok(Self { directory })
    }

    /// Begins receiving content. Fails with [`StorageError::Io`] when the storage cannot be written.
    pub fn upload(&self) -> Result<Upload, StorageError> {
        let content = NamedTempFile::new_in(&self.directory)?;
        let writer = content.as_file().try_clone()?;

        Ok(Upload {
            size: 0,
            content,
            writer: tokio::fs::File::from_std(writer),
        })
    }

    /// Keeps received content whole, written through to the disk, under a new key. Fails with
    /// [`StorageError::Io`] when it cannot be written.
    pub async fn keep(&self, upload: Upload) -> Result<StorageKey, StorageError> {
        let mut content = upload.finish().await?;

        let key = loop {
            let key = StorageKey::generate();

            match content.persist_noclobber(self.directory.join(&key)) {
                Ok(_) => break key,
                Err(error) if error.error.kind() == io::ErrorKind::AlreadyExists => content = error.file,
                Err(error) => return Err(error.error.into()),
            }
        };

        tokio::fs::File::open(&self.directory).await?.sync_all().await?;

        Ok(key)
    }

    /// The content kept under `key`. Fails with [`StorageError::NotFound`] when none is, and
    /// [`StorageError::Io`] when it cannot be read.
    pub async fn read(&self, key: &StorageKey) -> Result<tokio::fs::File, StorageError> {
        tokio::fs::File::open(self.directory.join(key))
            .await
            .map_err(|error| match error.kind() {
                io::ErrorKind::NotFound => StorageError::NotFound(key.clone()),
                _ => error.into(),
            })
    }

    /// Deletes the content kept under `key`, if any. Fails with [`StorageError::Io`] when it cannot be deleted.
    pub async fn delete(&self, key: &StorageKey) -> Result<(), StorageError> {
        match tokio::fs::remove_file(self.directory.join(key)).await {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error.into()),
            _ => Ok(()),
        }
    }
}

impl Upload {
    /// Appends `chunk` to the content received so far. Fails with [`StorageError::Io`] when it cannot be written.
    pub async fn write(&mut self, chunk: &[u8]) -> Result<(), StorageError> {
        self.writer.write_all(chunk).await?;
        self.size += chunk.len() as u64;

        Ok(())
    }

    /// The number of bytes received so far.
    pub fn size(&self) -> u64 {
        self.size
    }

    /// The content received, written through to the disk.
    async fn finish(mut self) -> Result<NamedTempFile, StorageError> {
        self.writer.flush().await?;
        self.writer.sync_all().await?;

        Ok(self.content)
    }
}

#[cfg(test)]
mod tests {
    use tempfile::TempDir;
    use tokio::io::AsyncReadExt;

    use super::*;

    #[tokio::test]
    async fn content_is_read_whole_under_its_key_until_deleted() {
        let directory = TempDir::new().unwrap();
        let storage = Storage::open(directory.path().join("storage/files")).unwrap();

        let mut upload = storage.upload().unwrap();
        upload.write(b"PK\x03\x04").await.unwrap();
        upload.write(b"\xff3D").await.unwrap();
        let key = storage.keep(upload).await.unwrap();
        let other_key = storage.keep(storage.upload().unwrap()).await.unwrap();

        let mut content = Vec::new();
        storage
            .read(&key)
            .await
            .unwrap()
            .read_to_end(&mut content)
            .await
            .unwrap();

        assert_ne!(key, other_key);
        assert_eq!(content, b"PK\x03\x04\xff3D");
        assert_eq!(key.as_str().parse::<StorageKey>().unwrap(), key);

        storage.delete(&key).await.unwrap();
        storage.delete(&key).await.unwrap();

        assert!(matches!(storage.read(&key).await, Err(StorageError::NotFound(_))));
        assert!(storage.read(&other_key).await.is_ok());
    }

    #[tokio::test]
    async fn discarded_uploads_leave_nothing_behind() {
        let directory = TempDir::new().unwrap();
        let storage = Storage::open(directory.path()).unwrap();
        let mut upload = storage.upload().unwrap();

        upload.write(b"partial").await.unwrap();
        drop(upload);

        assert_eq!(fs::read_dir(directory.path()).unwrap().count(), 0);
    }
}
