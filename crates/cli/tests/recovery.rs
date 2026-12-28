use std::process::Command;

use eyre::Result;

#[test]
fn restores_the_books_and_their_files_in_isolation() -> Result<()> {
    let status = Command::new("bash")
        .arg("../../deploy/test-backup")
        .env("ACEBAU_CLI", env!("CARGO_BIN_EXE_acebau"))
        .status()?;

    assert!(status.success());

    Ok(())
}
