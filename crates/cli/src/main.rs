//! Host-side administration of an Acebau Docker deployment.

mod backup;
mod storage;

use std::{
    io::Write,
    path::PathBuf,
    process::{Command, Stdio},
};

use clap::{Args, Parser, Subcommand};
use eyre::{Result, WrapErr, ensure, eyre};

use self::backup::Backup;

const DATABASE: [&str; 4] = ["-U", "acebau", "-d", "acebau"];
const STORAGE: &str = "/var/lib/acebau/storage";

#[derive(Parser)]
#[command(version, about)]
struct Cli {
    #[command(subcommand)]
    command: Operation,
}

#[derive(Subcommand)]
enum Operation {
    /// Check Docker access, PostgreSQL and the API's storage directory.
    Doctor(Source),
    /// Inspect stored files without modifying them.
    #[command(subcommand)]
    Storage(Storage),
    /// Back up the database and its files or recover an isolated copy.
    #[command(subcommand)]
    Backup(Action),
}

#[derive(Subcommand)]
enum Storage {
    /// Read all referenced files and check their sizes and available digests.
    Check(Source),
}

#[derive(Subcommand)]
enum Action {
    /// Write a snapshot to a new subdirectory and print its path.
    Create {
        #[command(flatten)]
        source: Source,
        /// Existing private destination directory.
        destination: PathBuf,
    },
    /// Rehearse a full restore and discard the isolated copy.
    Verify(Backup),
    /// Restore a trusted backup in isolation and print the new container ID.
    Restore(Backup),
}

#[derive(Args)]
struct Source {
    /// Running PostgreSQL container ID or name.
    database: String,
    /// Running API container ID or name from the same deployment.
    api: String,
}

impl Source {
    fn doctor(&self) -> Result<()> {
        Command::new("docker")
            .args(["exec", &self.database, "psql"])
            .args(DATABASE)
            .args(["-Xqc", "SELECT storage_key, size, content_hash FROM files LIMIT 0"])
            .stdout(Stdio::null())
            .checked()?;

        Command::new("docker")
            .args(["exec", &self.database, "pg_dump", "--version"])
            .checked()?;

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
            .checked()?;

        println!("Database, dump tool and storage accessible");

        Ok(())
    }
}

trait DockerCommand {
    fn checked(&mut self) -> Result<()>;
    fn feed(&mut self, data: &[u8]) -> Result<()>;
}

impl DockerCommand for Command {
    fn checked(&mut self) -> Result<()> {
        let status = self.status().wrap_err("could not run Docker")?;

        ensure!(status.success(), "Docker command failed ({status})");

        Ok(())
    }

    fn feed(&mut self, data: &[u8]) -> Result<()> {
        let mut child = self.stdin(Stdio::piped()).spawn()?;
        let written = child
            .stdin
            .take()
            .ok_or_else(|| eyre!("missing Docker input"))?
            .write_all(data);
        let status = child.wait()?;

        ensure!(status.success(), "Docker command failed ({status})");

        Ok(written?)
    }
}

fn main() -> Result<()> {
    match Cli::parse().command {
        Operation::Doctor(source) => source.doctor(),
        Operation::Storage(Storage::Check(source)) => source.check(),
        Operation::Backup(Action::Create { source, destination }) => source.create(&destination),
        Operation::Backup(Action::Verify(backup)) => backup.verify(),
        Operation::Backup(Action::Restore(backup)) => {
            println!("{}", backup.restore()?);

            Ok(())
        }
    }
}
