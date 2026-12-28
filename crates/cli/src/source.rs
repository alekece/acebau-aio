use std::{
    fs::File,
    io::{self, BufRead, BufReader, Write, stdout},
    process::{Child, Command, Stdio},
    string::FromUtf8Error,
};

use clap::Args;
use thiserror::Error;

use crate::{
    docker::{DATABASE, DockerCommand, DockerError, STORAGE},
    storage::{Files, StorageError},
};

#[derive(Debug, Error)]
pub enum SourceError {
    #[error(transparent)]
    Docker(#[from] DockerError),
    #[error(transparent)]
    Storage(#[from] StorageError),
    #[error(transparent)]
    Io(#[from] io::Error),
    #[error("could not read file list")]
    FileList,
    #[error("invalid file list encoding")]
    Encoding(#[from] FromUtf8Error),
    #[error("missing psql input")]
    MissingInput,
    #[error("missing psql output")]
    MissingOutput,
    #[error("could not export database snapshot")]
    Snapshot,
}

#[derive(Args)]
pub struct Source {
    /// Running PostgreSQL container ID or name.
    pub database: String,
    /// Running API container ID or name from the same deployment.
    pub api: String,
}

impl Source {
    pub fn doctor(&self) -> Result<(), SourceError> {
        Command::new("docker")
            .args(["exec", &self.database, "psql"])
            .args(DATABASE)
            .args(["-Xqc", "SELECT storage_key, size, content_hash FROM files LIMIT 0"])
            .stdout(Stdio::null())
            .check()?;

        Command::new("docker")
            .args(["exec", &self.database, "pg_dump", "--version"])
            .check()?;

        Command::new("docker")
            .args([
                "exec",
                &self.api,
                "sh",
                "-ec",
                "command -v tar && test -r \"$1\" && test -x \"$1\"",
                "sh",
                STORAGE,
            ])
            .stdout(Stdio::null())
            .check()?;

        writeln!(stdout(), "Database, dump tool and storage accessible")?;

        Ok(())
    }

    pub fn check(&self) -> Result<(), SourceError> {
        self.files(None)?.check(&self.api).map_err(SourceError::Storage)
    }

    pub fn save(&self, dump: File, archive: File) -> Result<(), SourceError> {
        self.files(Some(dump))?
            .archive(&self.api, archive)
            .map_err(SourceError::Storage)
    }

    fn files(&self, dump: Option<File>) -> Result<Files, SourceError> {
        let mut session = Command::new("docker")
            .args(["exec", "-i", &self.database, "psql"])
            .args(DATABASE)
            .args(["-XqAt", "-v", "ON_ERROR_STOP=1"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()?;

        let result = self.snapshot(&mut session, dump);
        let output = session.wait_with_output()?;

        result?;

        if !output.status.success() {
            return Err(SourceError::FileList);
        }

        Files::parse(&String::from_utf8(output.stdout)?).map_err(SourceError::Storage)
    }

    fn snapshot(&self, session: &mut Child, dump: Option<File>) -> Result<(), SourceError> {
        let mut input = session.stdin.take().ok_or(SourceError::MissingInput)?;

        if let Some(dump) = dump {
            // The exporting transaction must stay open until pg_dump imports its snapshot.
            writeln!(
                input,
                "BEGIN ISOLATION LEVEL REPEATABLE READ READ ONLY; SELECT pg_export_snapshot();"
            )?;

            let mut snapshot = String::new();
            let output = session.stdout.as_mut().ok_or(SourceError::MissingOutput)?;

            BufReader::new(output).read_line(&mut snapshot)?;

            if snapshot.trim().is_empty() {
                return Err(SourceError::Snapshot);
            }

            Command::new("docker")
                .args(["exec", &self.database, "pg_dump"])
                .args(DATABASE)
                .args(["-Fc", "--snapshot", snapshot.trim()])
                .stdout(dump)
                .check()?;
        }

        writeln!(
            input,
            "SELECT DISTINCT storage_key, size, encode(content_hash, 'hex') FROM files;"
        )?;

        Ok(())
    }
}
