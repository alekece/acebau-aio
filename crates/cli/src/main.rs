//! Host-side administration of an Acebau Docker deployment.

mod backup;
mod docker;
mod source;
mod storage;

use std::path::PathBuf;

use clap::{Parser, Subcommand};
use eyre::Result;

use self::{backup::Backup, source::Source};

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

fn main() -> Result<()> {
    match Cli::parse().command {
        Operation::Doctor(source) => source.doctor()?,
        Operation::Storage(Storage::Check(source)) => source.check()?,
        Operation::Backup(Action::Create { source, destination }) => Backup::create(&source, &destination)?,
        Operation::Backup(Action::Verify(backup)) => backup.verify()?,
        Operation::Backup(Action::Restore(backup)) => backup.restore()?,
    }

    Ok(())
}
