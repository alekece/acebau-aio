//! Financial evidence retained with its record, including superseded originals.

use crate::{Connection, Error, Executor, Handle, Record, handle::AsRepository, models::File};

/// The record and purpose whose latest upload is current.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FinancialDocument {
    pub purpose: DocumentPurpose,
    pub record_id: i64,
}

/// The kind of record and the role of the original on that record.
#[derive(Debug, Clone, Copy, PartialEq, Eq, sqlx::Type)]
#[sqlx(type_name = "document_purpose", rename_all = "snake_case")]
pub enum DocumentPurpose {
    SalesInvoice,
    PurchaseEvidence,
    BankStatement,
    FilingReceipt,
    PaymentProof,
}

impl DocumentPurpose {
    /// Whether the original extension and the content signature agree on an accepted format.
    pub fn accepts(self, extension: Option<&str>, header: &[u8]) -> bool {
        match extension {
            Some("pdf") => header.starts_with(b"%PDF-"),
            Some("jpg" | "jpeg") if self != Self::BankStatement => header.starts_with(b"\xff\xd8\xff"),
            Some("png") if self != Self::BankStatement => header.starts_with(b"\x89PNG\r\n\x1a\n"),
            _ => false,
        }
    }
}

impl<C: Connection> Handle<'_, C, File, AsRepository> {
    /// Retains a new library file for this purpose, preserving all earlier versions.
    /// Fails if the record identifier or document format is invalid.
    pub async fn insert_document(
        mut self,
        document: FinancialDocument,
        file: &File,
        header: &[u8],
    ) -> Result<Record<File>, Error> {
        if document.record_id <= 0 || !document.purpose.accepts(file.extension.as_deref(), header) {
            return Err(Error::InvalidValue("invalid financial document".into()));
        }

        let mut transaction = self.begin().await?;
        let record = transaction.repository::<File>().insert(file).await?;

        sqlx::query("INSERT INTO financial_documents (file_id, purpose, record_id) VALUES ($1, $2, $3)")
            .bind(record.id)
            .bind(document.purpose)
            .bind(document.record_id)
            .execute(transaction.executor())
            .await?;

        transaction.commit().await?;

        Ok(record)
    }

    /// The current file first, then its predecessors, or no files when the document is missing.
    pub async fn document_history(mut self, document: FinancialDocument) -> Result<Vec<Record<File>>, Error> {
        let files = sqlx::query_as(
            "SELECT files.* FROM financial_documents JOIN files ON files.id = file_id
             WHERE purpose = $1 AND record_id = $2 ORDER BY file_id DESC",
        )
        .bind(document.purpose)
        .bind(document.record_id)
        .fetch_all(self.executor())
        .await?;

        Ok(files)
    }
}

#[cfg(test)]
mod tests {
    use super::DocumentPurpose;

    #[test]
    fn financial_documents_require_matching_extensions_and_signatures() {
        for purpose in [
            DocumentPurpose::SalesInvoice,
            DocumentPurpose::PurchaseEvidence,
            DocumentPurpose::BankStatement,
            DocumentPurpose::FilingReceipt,
            DocumentPurpose::PaymentProof,
        ] {
            let images = purpose != DocumentPurpose::BankStatement;

            assert!(purpose.accepts(Some("pdf"), b"%PDF-1.7"));
            assert_eq!(purpose.accepts(Some("jpg"), b"\xff\xd8\xff"), images);
            assert_eq!(purpose.accepts(Some("jpeg"), b"\xff\xd8\xff"), images);
            assert_eq!(purpose.accepts(Some("png"), b"\x89PNG\r\n\x1a\n"), images);
            assert!(!purpose.accepts(Some("pdf"), b"\xff\xd8\xff"));
            assert!(!purpose.accepts(Some("png"), b"%PDF-1.7"));
            assert!(!purpose.accepts(Some("gif"), b"GIF89a"));
            assert!(!purpose.accepts(None, b"%PDF-1.7"));
        }
    }
}
