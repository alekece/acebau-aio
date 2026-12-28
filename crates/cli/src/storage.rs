use std::{
    collections::HashMap,
    fs::File,
    io::{self, Read, Seek, Write, stderr, stdout},
    process::{Command, Stdio},
};

use acebau_storage::{Error as KeyError, StorageKey};
use sha2::{Digest, Sha256};
use tar::{Archive, Builder};
use tempfile::tempfile;
use thiserror::Error;

use crate::docker::{DockerCommand, DockerError, STORAGE};

#[derive(Debug, Error)]
pub enum StorageError {
    #[error(transparent)]
    Docker(#[from] DockerError),
    #[error(transparent)]
    Io(#[from] io::Error),
    #[error(transparent)]
    Key(#[from] KeyError),
    #[error("invalid file row")]
    InvalidRow,
    #[error("conflicting file sizes")]
    ConflictingSizes,
    #[error("conflicting file hashes")]
    ConflictingHashes,
    #[error("could not list storage")]
    Listing,
    #[error("invalid archive path")]
    InvalidPath,
    #[error("unexpected file {0}")]
    UnexpectedFile(StorageKey),
    #[error("invalid file {0}")]
    InvalidFile(StorageKey),
    #[error("file {0} does not match the database")]
    ContentMismatch(StorageKey),
    #[error("incomplete storage archive")]
    IncompleteArchive,
}

struct Content {
    size: u64,
    checksum: Option<String>,
}

pub struct Files(HashMap<StorageKey, Content>);

pub trait Checksum: Read {
    fn sha256(&mut self) -> io::Result<String> {
        let mut hash = Sha256::new();
        let mut buffer = [0; 65536];

        loop {
            let count = self.read(&mut buffer)?;

            if count == 0 {
                return Ok(hex::encode(hash.finalize()));
            }

            hash.update(&buffer[..count]);
        }
    }
}

impl Files {
    pub fn parse(rows: &str) -> Result<Self, StorageError> {
        let mut files = HashMap::new();

        for row in rows.lines() {
            let [key, size, hash] = row
                .split('|')
                .collect::<Vec<_>>()
                .try_into()
                .map_err(|_| StorageError::InvalidRow)?;

            let key = key.parse::<StorageKey>()?;
            let size = size.parse().map_err(|_| StorageError::InvalidRow)?;
            let content = files.entry(key).or_insert(Content { size, checksum: None });

            if content.size != size {
                return Err(StorageError::ConflictingSizes);
            }

            // Older references to the same content can lack a digest.
            if !hash.is_empty() {
                if content.checksum.as_ref().is_some_and(|known| known != hash) {
                    return Err(StorageError::ConflictingHashes);
                }

                content.checksum = Some(hash.to_owned());
            }
        }

        Ok(Self(files))
    }

    pub fn check(self, api: &str) -> Result<(), StorageError> {
        let count = self.0.len();

        let listing = Command::new("docker")
            .args(["exec", api, "ls", "-1", STORAGE])
            .stderr(Stdio::inherit())
            .output()?;

        if !listing.status.success() {
            return Err(StorageError::Listing);
        }

        for key in String::from_utf8_lossy(&listing.stdout)
            .lines()
            .filter_map(|name| name.parse::<StorageKey>().ok())
        {
            if !self.0.contains_key(&key) {
                writeln!(stderr(), "Unreferenced storage key {key}")?;
            }
        }

        self.archive(api, tempfile()?)?;
        writeln!(stdout(), "{count} referenced files verified")?;

        Ok(())
    }

    pub fn archive(self, api: &str, mut file: File) -> Result<(), StorageError> {
        if self.0.is_empty() {
            Builder::new(file).finish()?;

            return Ok(());
        }

        let mut keys = Vec::new();

        for key in self.0.keys() {
            writeln!(keys, "{key}")?;
        }

        Command::new("docker")
            .args(["exec", "-i", api, "tar", "-C", STORAGE, "-cf", "-", "-T", "-"])
            .stdout(file.try_clone()?)
            .feed(&keys)?;

        file.rewind()?;

        self.validate(file)
    }

    fn validate(mut self, file: File) -> Result<(), StorageError> {
        for entry in Archive::new(file).entries()? {
            let mut entry = entry?;

            let key = entry
                .path()?
                .to_str()
                .ok_or(StorageError::InvalidPath)?
                .parse::<StorageKey>()?;

            let Some(content) = self.0.remove(&key) else {
                return Err(StorageError::UnexpectedFile(key));
            };

            if !entry.header().entry_type().is_file() || entry.size() != content.size {
                return Err(StorageError::InvalidFile(key));
            }

            if let Some(expected) = content.checksum
                && entry.sha256()? != expected
            {
                return Err(StorageError::ContentMismatch(key));
            }
        }

        if !self.0.is_empty() {
            return Err(StorageError::IncompleteArchive);
        }

        Ok(())
    }
}

impl<R: Read> Checksum for R {}

#[cfg(test)]
mod tests {
    use tar::Header;

    use super::*;

    #[test]
    fn rejects_unsafe_paths_and_inconsistent_shared_files() {
        let key = StorageKey::generate();

        assert!(matches!(
            Files::parse("../config.toml|5|"),
            Err(StorageError::Key(KeyError::InvalidKey))
        ));
        assert!(matches!(Files::parse("bad row"), Err(StorageError::InvalidRow)));
        assert!(matches!(
            Files::parse(&format!("{key}|x|")),
            Err(StorageError::InvalidRow)
        ));
        assert!(matches!(
            Files::parse(&format!("{key}|1|\n{key}|2|")),
            Err(StorageError::ConflictingSizes)
        ));
        assert!(matches!(
            Files::parse(&format!("{key}|5|aa\n{key}|5|bb")),
            Err(StorageError::ConflictingHashes)
        ));
    }

    #[test]
    fn distinguishes_missing_files_from_corrupt_content() -> Result<(), StorageError> {
        let key = StorageKey::generate();
        let rows = format!("{key}|5|{}", hex::encode(Sha256::digest(b"proof")));
        let mut archive = Builder::new(tempfile()?);

        let mut header = Header::new_gnu();

        header.set_size(5);
        archive.append_data(&mut header, key.as_str(), &b"wrong"[..])?;

        let mut file = archive.into_inner()?;

        file.rewind()?;
        assert!(
            matches!(Files::parse(&rows)?.validate(file), Err(StorageError::ContentMismatch(found)) if found == key)
        );
        assert!(matches!(
            Files::parse(&rows)?.validate(tempfile()?),
            Err(StorageError::IncompleteArchive)
        ));

        Ok(())
    }
}
