use std::{fs, io, path::PathBuf};

use sha2::{Digest, Sha256};
use tempfile::NamedTempFile;
use tokio::{
    fs::read_dir,
    io::{AsyncReadExt, AsyncWriteExt},
};

use crate::{Error, StorageKey};

/// Where content is kept: a directory holding each content whole, under the key it was given.
#[derive(Debug, Clone)]
pub struct Storage {
    directory: PathBuf,
}

/// Content being received into a [`Storage`]. Dropping it discards what it received.
#[derive(Debug)]
pub struct Upload {
    size: u64,
    header: Vec<u8>,
    hash: Sha256,
    content: NamedTempFile,
    writer: tokio::fs::File,
}

impl Storage {
    /// The storage in `directory`, created when missing. Fails with [`Error::Open`] when it cannot be
    /// created.
    pub fn open(directory: impl Into<PathBuf>) -> Result<Self, Error> {
        let directory = directory.into();

        fs::create_dir_all(&directory).map_err(|source| Error::Open {
            path: directory.clone(),
            source,
        })?;

        Ok(Self { directory })
    }

    /// Fails with [Error::Io] if the directory holding the files is unavailable.
    pub async fn check_access(&self) -> Result<(), Error> {
        let _ = read_dir(&self.directory).await?;

        Ok(())
    }

    /// Begins receiving content. Fails with [`Error::Io`] when the storage cannot be written.
    pub fn upload(&self) -> Result<Upload, Error> {
        let content = NamedTempFile::new_in(&self.directory)?;
        let writer = content.as_file().try_clone()?;

        Ok(Upload {
            size: 0,
            header: Vec::new(),
            hash: Sha256::new(),
            content,
            writer: tokio::fs::File::from_std(writer),
        })
    }

    /// Keeps received content whole, written through to the disk, under `key`. Fails with [`Error::Io`] when it
    /// cannot be written, including when content is already kept under `key`.
    pub async fn keep(&self, upload: Upload, key: &StorageKey) -> Result<(), Error> {
        upload
            .finish()
            .await?
            .persist_noclobber(self.directory.join(key))
            .map_err(|error| error.error)?;

        tokio::fs::File::open(&self.directory).await?.sync_all().await?;

        Ok(())
    }

    /// The content kept under `key`. Fails with [`Error::NotFound`] when none is, and
    /// [`Error::Io`] when it cannot be read.
    pub async fn read(&self, key: &StorageKey) -> Result<tokio::fs::File, Error> {
        tokio::fs::File::open(self.directory.join(key))
            .await
            .map_err(|error| match error.kind() {
                io::ErrorKind::NotFound => Error::NotFound(key.clone()),
                _ => error.into(),
            })
    }

    /// The digest of existing content whose upload predates stored digests.
    pub async fn digest(mut content: tokio::fs::File) -> Result<Vec<u8>, Error> {
        let mut hash = Sha256::new();
        let mut buffer = vec![0; 65536];

        loop {
            let size = content.read(&mut buffer).await?;

            if size == 0 {
                return Ok(hash.finalize().to_vec());
            }

            hash.update(&buffer[..size]);
        }
    }

    /// Deletes the content kept under `key`, if any. Fails with [`Error::Io`] when it cannot be deleted.
    pub async fn delete(&self, key: &StorageKey) -> Result<(), Error> {
        match tokio::fs::remove_file(self.directory.join(key)).await {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error.into()),
            _ => Ok(()),
        }
    }
}

impl Upload {
    /// Appends `chunk` to the content received so far. Fails with [`Error::Io`] when it cannot be written.
    pub async fn write(&mut self, chunk: &[u8]) -> Result<(), Error> {
        self.writer.write_all(chunk).await?;
        self.header
            .extend_from_slice(&chunk[..chunk.len().min(8 - self.header.len())]);
        self.hash.update(chunk);
        self.size += chunk.len() as u64;

        Ok(())
    }

    /// The first eight bytes received, or the whole upload if shorter.
    pub fn header(&self) -> &[u8] {
        &self.header
    }

    /// The digest of the bytes received so far.
    pub fn digest(&self) -> Vec<u8> {
        self.hash.clone().finalize().to_vec()
    }

    /// The number of bytes received so far.
    pub fn size(&self) -> u64 {
        self.size
    }

    /// The content received, written through to the disk.
    async fn finish(mut self) -> Result<NamedTempFile, Error> {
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
        assert_eq!(upload.header(), b"PK\x03\x04\xff3D");

        let key = StorageKey::generate();
        storage.keep(upload, &key).await.unwrap();
        let other_key = StorageKey::generate();
        storage.keep(storage.upload().unwrap(), &other_key).await.unwrap();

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

        assert!(matches!(storage.read(&key).await, Err(Error::NotFound(_))));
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
