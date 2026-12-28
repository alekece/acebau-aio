//! Run the compiled CLI against disposable PostgreSQL and storage volumes.

use std::{
    fs::{self, File},
    io::{Seek, Write, pipe},
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread::{panicking, sleep},
    time::Duration,
};

use eyre::{Result, bail, ensure, eyre};
use tar::Archive;
use tempfile::{tempdir, tempfile};

const CLI: &str = env!("CARGO_BIN_EXE_acebau");
const FILE: &str = "/var/lib/acebau/storage/aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const ORPHAN: &str = "/var/lib/acebau/storage/bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

const BOOKS: &str = "
INSERT INTO receipt_entries (original_id, reason, collection_date, customer, origin, nature, activity,
                             payment_method, net, vat, gross) VALUES
    (NULL, NULL, '2026-04-04', 'Example', 'Shop', 'Sale', 'Goods', 'Card', 10, 2, 12),
    (1, 'Correction', '2026-04-04', 'Example', 'Shop', 'Sale', 'Goods', 'Card', 15, 3, 18);
INSERT INTO monthly_returns (period, authority, filing_date, amount, figures, receipt_entries, purchase_entries)
    VALUES ('2026-04-01', 'tva', '2026-05-01', 3, ARRAY[('VAT', 3)::declared_figure], '{2}', '{}');
INSERT INTO files (name, size, storage_key, content_hash, protected)
    VALUES ('receipt.txt', 5, repeat('a', 32), sha256('proof'), true);
INSERT INTO financial_documents VALUES (1, 'filing_receipt', 1);
INSERT INTO files (name, size, storage_key) VALUES ('copy.txt', 5, repeat('a', 32));";

const RECORDS: &str = "
SELECT sum(gross) FROM receipts;
SELECT * FROM receipt_entries ORDER BY entry_id;
SELECT * FROM declarations;
SELECT record_id, purpose, name, storage_key FROM financial_documents JOIN files ON files.id = file_id;";

struct Container(String);

trait Run {
    fn run(&mut self) -> Result<String>;
    fn fails(&mut self, message: &str) -> Result<()>;
}

impl Container {
    fn source() -> Result<Self> {
        let id = Command::new("docker")
            .args(["run", "--rm", "-d", "--network", "none", "-e", "POSTGRES_USER=acebau"])
            .args([
                "-e",
                "POSTGRES_HOST_AUTH_METHOD=trust",
                "-v",
                "/var/lib/acebau/storage",
                "postgres:19-alpine",
            ])
            .run()?;

        let source = Self(id);

        for _ in 0..60 {
            if source
                .exec("pg_isready")
                .args(["-qh", "127.0.0.1", "-U", "acebau"])
                .status()?
                .success()
            {
                source.migrate()?;

                return Ok(source);
            }

            sleep(Duration::from_secs(1));
        }

        bail!("test database did not start")
    }

    fn exec(&self, program: &str) -> Command {
        let mut command = Command::new("docker");

        command.args(["exec", "-i", &self.0, program]);

        command
    }

    fn migrate(&self) -> Result<()> {
        let mut paths = fs::read_dir("../database/migrations")?
            .map(|entry| entry.map(|file| file.path()))
            .collect::<Result<Vec<_>, _>>()?;

        paths.sort();

        let mut migrations = tempfile()?;

        for path in paths {
            if path.extension().is_some_and(|ext| ext == "sql") {
                writeln!(migrations, "{}", fs::read_to_string(path)?)?;
            }
        }

        migrations.rewind()?;
        self.psql().stdin(migrations).run()?;

        Ok(())
    }

    fn psql(&self) -> Command {
        let mut command = self.exec("psql");

        command.args(["-XqAt", "-U", "acebau", "-v", "ON_ERROR_STOP=1"]);

        command
    }

    fn sql(&self, sql: &str) -> Result<String> {
        self.psql().args(["-c", sql]).run()
    }

    fn store(&self, content: &[u8]) -> Result<()> {
        let (reader, mut writer) = pipe()?;

        writer.write_all(content)?;
        drop(writer);
        self.exec("tee").arg(FILE).stdin(reader).run()?;

        Ok(())
    }

    fn create(&self, destination: &Path) -> Command {
        let mut command = Command::new(CLI);

        command.args(["backup", "create", &self.0, &self.0]).arg(destination);

        command
    }

    fn check(&self) -> Command {
        let mut command = Command::new(CLI);

        command.args(["storage", "check", &self.0, &self.0]);

        command
    }

    fn restore(snapshot: &Path) -> Result<Self> {
        Ok(Self(Command::new(CLI).args(["backup", "restore"]).arg(snapshot).run()?))
    }
}

impl Drop for Container {
    fn drop(&mut self) {
        let stopped = Command::new("docker")
            .args(["stop", &self.0])
            .stdout(Stdio::null())
            .status();

        if !panicking() {
            assert!(
                stopped.is_ok_and(|status| status.success()),
                "could not stop {}",
                self.0
            );
        }
    }
}

impl Run for Command {
    fn run(&mut self) -> Result<String> {
        let output = self.output()?;

        ensure!(
            output.status.success(),
            "{self:?} failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );

        Ok(String::from_utf8(output.stdout)?.trim_end().to_owned())
    }

    fn fails(&mut self, message: &str) -> Result<()> {
        let output = self.output()?;
        let error = String::from_utf8_lossy(&output.stderr);

        assert!(!output.status.success(), "{self:?} succeeded unexpectedly");
        assert!(error.contains(message), "{self:?} failed with {error}");

        Ok(())
    }
}

fn check_closed_pipe(snapshot: &Path, action: &str) -> Result<()> {
    let (reader, writer) = pipe()?;

    drop(reader);

    let output = Command::new(CLI)
        .args(["backup", action])
        .arg(snapshot)
        .stdout(writer)
        .output()?;

    let error = String::from_utf8(output.stderr)?;

    let id = error
        .lines()
        .find_map(|line| line.split_once("recovery container ").map(|(_, id)| id))
        .filter(|id| id.len() == 64 && id.bytes().all(|byte| byte.is_ascii_hexdigit()))
        .ok_or_else(|| eyre!("missing recovery ID in {error}"))?;

    let running = Command::new("docker")
        .args([
            "ps",
            "-q",
            "--no-trunc",
            "--filter",
            &format!("id={id}"),
            "--filter",
            "label=acebau.recovery=true",
        ])
        .run()?;

    if !running.is_empty() {
        assert_eq!(running, id);

        let leaked = Container(running);

        bail!("{action} left recovery container {} running", leaked.0);
    }

    assert!(!output.status.success());
    assert!(error.contains("Broken pipe"), "{error}");

    Ok(())
}

#[test]
fn restores_the_books_and_their_files_in_isolation() -> Result<()> {
    let source = Container::source()?;
    let work = tempdir()?;
    let destination = work.path();
    let empty = PathBuf::from(source.create(destination).run()?);

    {
        let copy = Container::restore(&empty)?;

        assert_eq!(copy.sql("SELECT count(*) FROM files")?, "0");
    }

    source.sql(BOOKS)?;
    source.create(destination).fails("Docker command failed")?;
    source.check().fails("Docker command failed")?;
    assert_eq!(fs::read_dir(destination)?.count(), 1);

    source.store(b"wrong")?;
    source.create(destination).fails("does not match")?;
    assert_eq!(fs::read_dir(destination)?.count(), 1);

    source.store(b"proof")?;
    source.exec("touch").arg(ORPHAN).run()?;
    Command::new(CLI).args(["doctor", &source.0, &source.0]).run()?;

    let check = source.check().output()?;

    assert!(check.status.success());
    assert!(String::from_utf8(check.stderr)?.contains("Unreferenced storage key bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"));
    source.exec("test").args(["-f", ORPHAN]).run()?;

    let snapshot = PathBuf::from(source.create(destination).run()?);

    assert_eq!(snapshot.metadata()?.permissions().mode() & 0o777, 0o700);

    let mut archive = Archive::new(File::open(snapshot.join("storage.tar"))?);
    let mut entries = archive.entries()?;

    assert_eq!(
        entries.next().ok_or_else(|| eyre!("missing proof"))??.path()?.as_ref(),
        Path::new("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa")
    );
    assert!(entries.next().is_none());

    Command::new(CLI).args(["backup", "verify"]).arg(&snapshot).run()?;
    check_closed_pipe(&snapshot, "restore")?;
    check_closed_pipe(&snapshot, "verify")?;

    let expected = source.sql(RECORDS)?;
    let copy = Container::restore(&snapshot)?;

    assert_eq!(copy.sql(RECORDS)?, expected);
    assert_eq!(
        Command::new("docker")
            .args(["exec", "-u", "10001", &copy.0, "cat", FILE])
            .run()?,
        "proof"
    );
    assert_eq!(
        Command::new("docker")
            .args(["inspect", "-f", "{{.HostConfig.NetworkMode}}", &copy.0])
            .run()?,
        "none"
    );
    assert_eq!(
        Command::new("docker")
            .args([
                "inspect",
                "-f",
                r#"{{index .Config.Labels "acebau.recovery"}}"#,
                &copy.0
            ])
            .run()?,
        "true"
    );

    copy.sql("UPDATE receipt_entries SET customer = 'Rehearsal'")?;
    assert_eq!(source.sql(RECORDS)?, expected);
    assert_eq!(source.exec("cat").arg(FILE).run()?, "proof");

    File::options()
        .append(true)
        .open(snapshot.join("database.dump"))?
        .write_all(b"x")?;

    for action in ["verify", "restore"] {
        Command::new(CLI)
            .args(["backup", action])
            .arg(&snapshot)
            .fails("checksum mismatch")?;
    }

    Ok(())
}
