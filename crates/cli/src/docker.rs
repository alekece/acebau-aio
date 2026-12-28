use std::{
    io::{self, Write},
    process::{Command, ExitStatus, Stdio},
};

use thiserror::Error;

pub const DATABASE: [&str; 4] = ["-U", "acebau", "-d", "acebau"];
pub const STORAGE: &str = "/var/lib/acebau/storage";

#[derive(Debug, Error)]
pub enum DockerError {
    #[error("could not run Docker")]
    Run(#[from] io::Error),
    #[error("Docker command failed ({0})")]
    Failed(ExitStatus),
    #[error("missing Docker input")]
    MissingInput,
}

pub trait DockerCommand {
    fn check(&mut self) -> Result<(), DockerError>;
    fn feed(&mut self, data: &[u8]) -> Result<(), DockerError>;
}

impl DockerCommand for Command {
    fn check(&mut self) -> Result<(), DockerError> {
        let status = self.status()?;

        if !status.success() {
            return Err(DockerError::Failed(status));
        }

        Ok(())
    }

    fn feed(&mut self, data: &[u8]) -> Result<(), DockerError> {
        let mut child = self.stdin(Stdio::piped()).spawn()?;
        let written = child.stdin.take().ok_or(DockerError::MissingInput)?.write_all(data);
        let status = child.wait()?;

        if !status.success() {
            return Err(DockerError::Failed(status));
        }

        written.map_err(DockerError::Run)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distinguishes_a_missing_executable_from_a_failed_command() {
        assert!(matches!(Command::new("").check(), Err(DockerError::Run(_))));
        assert!(matches!(Command::new("false").check(), Err(DockerError::Failed(status)) if !status.success()));
    }
}
