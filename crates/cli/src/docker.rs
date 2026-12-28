use std::{
    io::Write,
    process::{Command, Stdio},
};

use eyre::{Result, WrapErr, ensure, eyre};

pub const DATABASE: [&str; 4] = ["-U", "acebau", "-d", "acebau"];
pub const STORAGE: &str = "/var/lib/acebau/storage";

pub trait DockerCommand {
    fn check(&mut self) -> Result<()>;
    fn feed(&mut self, data: &[u8]) -> Result<()>;
}

impl DockerCommand for Command {
    fn check(&mut self) -> Result<()> {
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
