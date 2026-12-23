//! Statements received for preview or confirmation.

use acebau_database::{
    Connection, IsolationLevel,
    models::{DocumentPurpose, FileId},
    views::bank::{BankImport, ConfirmedStatement},
};
use acebau_financial::{
    pdf::Pdf,
    statement::{Error as StatementError, RevolutFormat},
};
use acebau_storage::StorageKey;
use tokio::task::spawn_blocking;

use crate::{
    file::{FileLibrary, ReceivedFile},
    json::JsonFile,
    response::ErrorResponse,
};

pub struct StatementUpload {
    file: ReceivedFile,
    pub import: Result<BankImport, StatementError>,
}

impl StatementUpload {
    pub async fn receive(file_library: &FileLibrary, body: JsonFile) -> Result<Self, ErrorResponse> {
        let (name, bytes) = body.into_bytes()?;
        let file = file_library.receive_bytes(name, &bytes).await?;

        let import = if DocumentPurpose::BankStatement.accepts(file.name.extension().as_deref(), file.content.header())
        {
            let digest = file.content.digest();

            spawn_blocking(move || BankImport::parse::<RevolutFormat>(&Pdf::load(&bytes)?, digest))
                .await
                .map_err(|_| ErrorResponse::unavailable())?
        } else {
            Err(StatementError::Unsupported)
        };

        Ok(Self { file, import })
    }

    /// Retains the PDF only after every account has been recorded successfully.
    pub async fn confirm(self, file_library: &mut FileLibrary, confirmation: &str) -> Result<FileId, ErrorResponse> {
        let file = self.file;
        let import = self.import.map_err(|_| ErrorResponse::invalid_input())?;
        let key = StorageKey::generate();
        let metadata = file.metadata(&key, None);
        let mut transaction = file_library.database.begin_with(IsolationLevel::Serializable).await?;

        let result = import
            .confirm(&mut transaction, confirmation, metadata, file.content.header())
            .await?;

        let id = match result {
            ConfirmedStatement::Existing(id) => id,
            ConfirmedStatement::New(id) => {
                file_library.storage.keep(file.content, &key).await?;

                id
            }
        };

        transaction.commit().await?;

        Ok(id)
    }
}
