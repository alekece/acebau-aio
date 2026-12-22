//! Supporting documents kept with a financial record, including earlier versions.

use crate::{
    Connection, Error, Executor, Handle, Record,
    handle::AsRepository,
    models::{Declaration, DeclarationId, File, Invoice, InvoiceId, Purchase, PurchaseId},
};

/// A supporting document for a financial record.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FinancialDocument {
    pub purpose: DocumentPurpose,
    pub record_id: i64,
}

/// What the document proves.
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
    /// Bank statements must be PDFs. Other documents may also be JPEG or PNG images.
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
    /// Fails with [Error::NotFound] for an unknown invoice, purchase or return and with [Error::InvalidValue]
    /// for an invalid identifier or format.
    pub async fn insert_document(
        mut self,
        document: FinancialDocument,
        mut file: File,
        header: &[u8],
    ) -> Result<Record<File>, Error> {
        if document.record_id <= 0 || !document.purpose.accepts(file.extension.as_deref(), header) {
            return Err(Error::InvalidValue("invalid financial document".into()));
        }

        file.protected = true;

        let mut transaction = self.begin().await?;

        if document.purpose == DocumentPurpose::SalesInvoice {
            transaction
                .repository::<Invoice>()
                .ensure_exists(InvoiceId(document.record_id))
                .await?;
        } else if document.purpose == DocumentPurpose::PurchaseEvidence {
            transaction
                .repository::<Purchase>()
                .ensure_exists(PurchaseId(document.record_id))
                .await?;
        } else if matches!(
            document.purpose,
            DocumentPurpose::FilingReceipt | DocumentPurpose::PaymentProof
        ) {
            transaction
                .repository::<Declaration>()
                .ensure_exists(DeclarationId(document.record_id))
                .await?;
        }

        let record = transaction.repository::<File>().insert(&file).await?;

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
