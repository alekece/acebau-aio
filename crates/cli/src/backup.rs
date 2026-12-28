use std::{
    fs::{self, File, Permissions},
    io::{Write, stdout},
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread::sleep,
    time::Duration,
};

use clap::Args;
use eyre::{Result, WrapErr, bail, ensure};
use tempfile::Builder;
use time::{OffsetDateTime, macros::format_description};

use crate::{
    docker::{DATABASE, DockerCommand, STORAGE},
    source::Source,
    storage::Checksum,
};

const DUMP: &str = "database.dump";
const ARCHIVE: &str = "storage.tar";
const SUMS: &str = "SHA256SUMS";

#[derive(Args)]
pub struct Backup {
    /// Completed backup directory.
    directory: PathBuf,
}

impl Backup {
    pub fn create(source: &Source, destination: &Path) -> Result<()> {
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

    fn checksums(directory: &Path) -> Result<String> {
        let dump = File::open(directory.join(DUMP))?.sha256()?;
        let archive = File::open(directory.join(ARCHIVE))?.sha256()?;

        Ok(format!("{dump}  {DUMP}\n{archive}  {ARCHIVE}\n"))
    }

    pub fn verify(&self) -> Result<()> {
        let container = self.recover()?;

        let result = Source {
            database: container.clone(),
            api: container.clone(),
        }
        .check();

        Self::stop(&container)?;
        result.wrap_err_with(|| format!("could not verify recovery container {container}"))?;

        writeln!(stdout(), "Isolated restore verified")?;

        Ok(())
    }

    pub fn restore(&self) -> Result<()> {
        let container = self.recover()?;

        if let Err(error) = writeln!(stdout(), "{container}") {
            Self::stop(&container)?;

            return Err(error).wrap_err_with(|| format!("could not report recovery container {container}"));
        }

        Ok(())
    }

    fn recover(&self) -> Result<String> {
        ensure!(
            Self::checksums(&self.directory)? == fs::read_to_string(self.directory.join(SUMS))?,
            "backup checksum mismatch"
        );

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

        ensure!(output.status.success(), "could not start isolated recovery");

        let container = String::from_utf8(output.stdout)?.trim().to_owned();

        ensure!(!container.is_empty(), "missing recovery container ID");

        if let Err(error) = self.load(&container) {
            Self::stop(&container)?;

            return Err(error);
        }

        Ok(container)
    }

    fn stop(container: &str) -> Result<()> {
        Command::new("docker")
            .args(["stop", container])
            .stdout(Stdio::null())
            .check()
    }

    fn load(&self, container: &str) -> Result<()> {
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
            .check()
    }

    fn wait_ready(container: &str) -> Result<()> {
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

        bail!("recovery database did not start")
    }
}
