mod revolut;

pub use revolut::RevolutProFrEur;

use crate::{Error, Statement};

/// A bank statement format that can be read locally.
pub trait StatementFormat {
    /// Returns every reconciled section in file order, preserving distinct movements
    /// and their source references. An unsupported or incomplete file, a rejected
    /// row or a balance or totals mismatch fails the whole preview.
    fn read(bytes: &[u8]) -> Result<Vec<Statement>, Error>;
}
