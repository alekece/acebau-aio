use lopdf::Error as PdfError;
use thiserror::Error as ThisError;

use crate::Source;

/// A statement that cannot be read and reconciled in full.
#[derive(Debug, PartialEq, Eq, ThisError)]
pub enum Error {
    /// The statement is incomplete, exceeds the selected limits or has an unsupported format.
    #[error("unsupported or incomplete bank statement")]
    Unsupported,
    /// A transaction cannot be interpreted at the given location.
    #[error("rejected transaction at {0}")]
    Rejected(Source),
    /// A transaction does not reconcile with the preceding balance.
    #[error("inconsistent running balance at {0}")]
    Balance(Source),
    /// The section totals do not reconcile with its movements.
    #[error("inconsistent statement totals for the section starting on page {page}")]
    Totals { page: usize },
}

impl From<PdfError> for Error {
    fn from(_: PdfError) -> Self {
        Self::Unsupported
    }
}
