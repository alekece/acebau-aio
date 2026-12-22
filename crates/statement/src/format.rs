mod revolut;

pub use revolut::RevolutFormat;

use crate::{Error, Statement};

/// A bank statement format that can be read locally.
pub trait StatementFormat {
    /// The document from which the statement is read.
    type Document;

    /// Returns every reconciled section in document order, preserving distinct
    /// movements and their source references. An unsupported or incomplete
    /// statement, a rejected row or a balance or totals mismatch fails the whole preview.
    fn parse(document: &Self::Document) -> Result<Vec<Statement>, Error>;
}
