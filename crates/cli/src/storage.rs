use std::{
    collections::HashMap,
    fs::File,
    io::{Read, Seek, Write, stderr, stdout},
    process::{Command, Stdio},
};

use acebau_storage::StorageKey;
use eyre::{Result, ensure, eyre};
use sha2::{Digest, Sha256};
use tar::{Archive, Builder};
use tempfile::tempfile;

use crate::docker::{DockerCommand, STORAGE};

struct Content {
    size: u64,
    checksum: Option<String>,
}

pub struct Files(HashMap<StorageKey, Content>);

pub trait Checksum: Read {
    fn sha256(&mut self) -> Result<String> {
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
    pub fn parse(rows: &str) -> Result<Self> {
        let mut files = HashMap::new();

        for row in rows.lines() {
            let [key, size, hash] = row
                .split('|')
                .collect::<Vec<_>>()
                .try_into()
                .map_err(|_| eyre!("invalid file row"))?;

            let key = key.parse::<StorageKey>()?;
            let size = size.parse()?;
            let content = files.entry(key).or_insert(Content { size, checksum: None });

            ensure!(content.size == size, "conflicting file sizes");

            // Older references to the same content can lack a digest.
            if !hash.is_empty() {
                ensure!(
                    content.checksum.as_ref().is_none_or(|known| known == hash),
                    "conflicting file hashes"
                );
                content.checksum = Some(hash.to_owned());
            }
        }

        Ok(Self(files))
    }

    pub fn check(self, api: &str) -> Result<()> {
        let count = self.0.len();

        let listing = Command::new("docker")
            .args(["exec", api, "ls", "-1", STORAGE])
            .stderr(Stdio::inherit())
            .output()?;

        ensure!(listing.status.success(), "could not list storage");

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

    pub fn archive(mut self, api: &str, mut file: File) -> Result<()> {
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

        for entry in Archive::new(file).entries()? {
            let mut entry = entry?;

            let key = entry
                .path()?
                .to_str()
                .ok_or_else(|| eyre!("invalid archive path"))?
                .parse::<StorageKey>()?;

            let content = self.0.remove(&key).ok_or_else(|| eyre!("unexpected file {key}"))?;

            ensure!(
                entry.header().entry_type().is_file() && entry.size() == content.size,
                "invalid file {key}"
            );

            if let Some(expected) = content.checksum {
                ensure!(entry.sha256()? == expected, "file {key} does not match the database");
            }
        }

        ensure!(self.0.is_empty(), "incomplete storage archive");

        Ok(())
    }
}

impl<R: Read> Checksum for R {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_unsafe_paths_and_inconsistent_shared_files() {
        let key = StorageKey::generate();

        assert!(Files::parse("../config.toml|5|").is_err());
        assert!(Files::parse(&format!("{key}|1|\n{key}|2|")).is_err());
        assert!(Files::parse(&format!("{key}|5|aa\n{key}|5|bb")).is_err());
    }
}
