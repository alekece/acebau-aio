use thiserror::Error;

/// Why a value was rejected.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum ValueError {
    #[error("the text is blank")]
    Blank,
    #[error("the text contains a NUL character")]
    Nul,
    #[error("the value is out of its range")]
    OutOfRange,
}
