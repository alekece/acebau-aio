mod revolut;

pub use revolut::RevolutFormat;

use crate::{Error, Statement};

/// A bank statement format that can be read locally.
pub trait StatementFormat {
    /// The settings for opening a statement in this format.
    type Options: Default;

    /// Reads the statement with the default settings for this format.
    /// The same errors apply as for [Self::read_with_options].
    fn read(bytes: &[u8]) -> Result<Vec<Statement>, Error> {
        Self::read_with_options(bytes, Self::Options::default())
    }

    /// Returns every reconciled section in file order, preserving distinct movements
    /// and their source references. An unsupported or incomplete file, a rejected
    /// row or a balance or totals mismatch fails the whole preview.
    /// A file exceeding the selected limits is [Error::Unsupported].
    fn read_with_options(bytes: &[u8], options: Self::Options) -> Result<Vec<Statement>, Error>;
}
