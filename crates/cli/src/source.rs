use std::{
    fs::File,
    io::{BufRead, BufReader, Write, stdout},
    process::{Child, Command, Stdio},
};

use clap::Args;
use eyre::{Result, ensure, eyre};

use crate::{
    docker::{DATABASE, DockerCommand, STORAGE},
    storage::Files,
};

#[derive(Args)]
pub struct Source {
    /// Running PostgreSQL container ID or name.
    pub database: String,
    /// Running API container ID or name from the same deployment.
    pub api: String,
}

impl Source {
    pub fn doctor(&self) -> Result<()> {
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

    pub fn check(&self) -> Result<()> {
        self.files(None)?.check(&self.api)
    }

    pub fn save(&self, dump: File, archive: File) -> Result<()> {
        self.files(Some(dump))?.archive(&self.api, archive)
    }

    fn files(&self, dump: Option<File>) -> Result<Files> {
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
        ensure!(output.status.success(), "could not read file list");

        Files::parse(&String::from_utf8(output.stdout)?)
    }

    fn snapshot(&self, session: &mut Child, dump: Option<File>) -> Result<()> {
        let mut input = session.stdin.take().ok_or_else(|| eyre!("missing psql input"))?;

        if let Some(dump) = dump {
            // The exporting transaction must stay open until pg_dump imports its snapshot.
            writeln!(
                input,
                "BEGIN ISOLATION LEVEL REPEATABLE READ READ ONLY; SELECT pg_export_snapshot();"
            )?;

            let mut snapshot = String::new();
            let output = session.stdout.as_mut().ok_or_else(|| eyre!("missing psql output"))?;

            BufReader::new(output).read_line(&mut snapshot)?;
            ensure!(!snapshot.trim().is_empty(), "could not export database snapshot");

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
