//! How much a transaction sees of what other transactions commit while it runs.

/// How much a transaction sees of what other transactions commit while it runs, ordered from the least to the most
/// isolated. A transaction begins at read committed unless asked otherwise.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum IsolationLevel {
    /// Each statement sees what was committed before it began.
    #[default]
    ReadCommitted,
    /// Every statement sees what was committed before the transaction's first statement.
    RepeatableRead,
    /// As repeatable read, and the transaction fails rather than commit a result no serial order would give.
    Serializable,
}

impl IsolationLevel {
    /// The statement that begins a transaction at this level.
    pub(crate) fn begin_statement(self) -> &'static str {
        match self {
            Self::ReadCommitted => "BEGIN ISOLATION LEVEL READ COMMITTED",
            Self::RepeatableRead => "BEGIN ISOLATION LEVEL REPEATABLE READ",
            Self::Serializable => "BEGIN ISOLATION LEVEL SERIALIZABLE",
        }
    }
}
