use std::{
    fs::{self, File, Permissions},
    io::{self, Write, stdout},
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread::sleep,
    time::Duration,
};

use clap::Args;
use tempfile::Builder;
use thiserror::Error;
use time::{OffsetDateTime, error::Format, macros::format_description};

use crate::{
    docker::{DATABASE, DockerCommand, DockerError, STORAGE},
    source::{Source, SourceError},
    storage::Checksum,
};

const DUMP: &str = "database.dump";
const ARCHIVE: &str = "storage.tar";
const SUMS: &str = "SHA256SUMS";

#[derive(Debug, Error)]
pub enum BackupError {
    #[error(transparent)]
    Docker(#[from] DockerError),
    #[error(transparent)]
    Source(#[from] SourceError),
    #[error(transparent)]
    Io(#[from] io::Error),
    #[error("could not format backup timestamp")]
    Timestamp(#[from] Format),
    #[error("backup checksum mismatch")]
    ChecksumMismatch,
    #[error("could not generate recovery password")]
    Password(#[from] getrandom::Error),
    #[error("could not start isolated recovery")]
    Start,
    #[error("missing or invalid recovery container ID")]
    ContainerId,
    #[error("recovery database did not start")]
    DatabaseUnavailable,
    #[error("could not verify recovery container {container}")]
    Verify { container: String, source: SourceError },
    #[error("could not report recovery container {container}")]
    Report { container: String, source: io::Error },
}

#[derive(Args)]
pub struct Backup {
    /// Completed backup directory.
    directory: PathBuf,
}

impl Backup {
    pub fn create(source: &Source, destination: &Path) -> Result<(), BackupError> {
        let timestamp =
            OffsetDateTime::now_utc().format(format_description!("[year][month][day]T[hour][minute][second]Z"))?;

        let work = Builder::new()
            .prefix(&format!("{timestamp}-"))
            .suffix(".partial")
            .permissions(Permissions::from_mode(0o700))
            .tempdir_in(destination)?;

        let directory = work.path();

        let archive = File::options()
            .create_new(true)
            .read(true)
            .write(true)
            .open(directory.join(ARCHIVE))?;

        source.save(File::create_new(directory.join(DUMP))?, archive)?;
        fs::write(directory.join(SUMS), Self::checksums(directory)?)?;

        let completed = directory.with_extension("");

        fs::rename(directory, &completed)?;
        writeln!(stdout(), "{}", completed.display())?;

        Ok(())
    }

    fn checksums(directory: &Path) -> io::Result<String> {
        let dump = File::open(directory.join(DUMP))?.sha256()?;
        let archive = File::open(directory.join(ARCHIVE))?.sha256()?;

        Ok(format!("{dump}  {DUMP}\n{archive}  {ARCHIVE}\n"))
    }

    pub fn verify(&self) -> Result<(), BackupError> {
        let container = self.recover()?;

        let result = Source {
            database: container.clone(),
            api: container.clone(),
        }
        .check();

        Self::stop(&container)?;
        result.map_err(|source| BackupError::Verify { container, source })?;

        writeln!(stdout(), "Isolated restore verified")?;

        Ok(())
    }

    pub fn restore(&self) -> Result<(), BackupError> {
        let container = self.recover()?;

        if let Err(source) = writeln!(stdout(), "{container}") {
            Self::stop(&container)?;

            return Err(BackupError::Report { container, source });
        }

        Ok(())
    }

    fn recover(&self) -> Result<String, BackupError> {
        if Self::checksums(&self.directory)? != fs::read_to_string(self.directory.join(SUMS))? {
            return Err(BackupError::ChecksumMismatch);
        }

        let mut password = [0; 32];

        getrandom::fill(&mut password)?;

        let output = Command::new("docker")
            .args([
                "run",
                "--rm",
                "-d",
                "--network",
                "none",
                "--label",
                "acebau.recovery=true",
                "-v",
                STORAGE,
            ])
            .args([
                "-e",
                "POSTGRES_USER=acebau",
                "-e",
                "POSTGRES_PASSWORD",
                "postgres:19-alpine",
            ])
            .env("POSTGRES_PASSWORD", hex::encode(password))
            .stderr(Stdio::inherit())
            .output()?;

        if !output.status.success() {
            return Err(BackupError::Start);
        }

        let container = String::from_utf8(output.stdout)
            .map_err(|_| BackupError::ContainerId)?
            .trim()
            .to_owned();

        if container.is_empty() {
            return Err(BackupError::ContainerId);
        }

        if let Err(error) = self.load(&container) {
            Self::stop(&container)?;

            return Err(error);
        }

        Ok(container)
    }

    fn stop(container: &str) -> Result<(), DockerError> {
        Command::new("docker")
            .args(["stop", container])
            .stdout(Stdio::null())
            .check()
    }

    fn load(&self, container: &str) -> Result<(), BackupError> {
        Self::wait_ready(container)?;

        Command::new("docker")
            .args(["exec", container, "chown", "10001", STORAGE])
            .check()?;

        Command::new("docker")
            .args(["exec", "-i", "-u", "10001", container, "tar", "-C", STORAGE, "-xf", "-"])
            .stdin(File::open(self.directory.join(ARCHIVE))?)
            .check()?;

        Command::new("docker")
            .args(["exec", "-i", container, "pg_restore"])
            .args(DATABASE)
            .arg("--single-transaction")
            .stdin(File::open(self.directory.join(DUMP))?)
            .check()?;

        Ok(())
    }

    fn wait_ready(container: &str) -> Result<(), BackupError> {
        // The temporary server used during initialization listens only on a Unix socket.
        for _ in 0..60 {
            let status = Command::new("docker")
                .args(["exec", container, "pg_isready", "-q", "-h", "127.0.0.1"])
                .args(DATABASE)
                .status()?;

            if status.success() {
                return Ok(());
            }

            sleep(Duration::from_secs(1));
        }

        Err(BackupError::DatabaseUnavailable)
    }
}

#[cfg(test)]
mod tests {
    use tempfile::tempdir;

    use super::*;

    #[test]
    fn rejects_damaged_backups_before_starting_docker() -> io::Result<()> {
        let directory = tempdir()?;

        let backup = Backup {
            directory: directory.path().to_owned(),
        };

        fs::write(directory.path().join(DUMP), b"dump")?;
        fs::write(directory.path().join(ARCHIVE), b"files")?;
        fs::write(directory.path().join(SUMS), Backup::checksums(directory.path())?)?;
        fs::write(directory.path().join(ARCHIVE), b"changed")?;

        assert!(matches!(backup.recover(), Err(BackupError::ChecksumMismatch)));

        Ok(())
    }
}
