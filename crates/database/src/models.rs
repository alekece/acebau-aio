//! Database models and their storage contracts.

mod environment;

/// A stored business type, with the types that create and change it.
pub trait Record {
    /// The identifier the database gives a record.
    type Id;
    /// The fields of a record to create.
    type New;
    /// The fields of a record to change; those left out keep their value.
    type Changeset;

    fn id(&self) -> Self::Id;
}
