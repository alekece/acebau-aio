use std::fmt;

use sqlx::{FromRow, postgres::PgRow};

use crate::{Entity, Record};

/// A stored entity with metadata `M`, read beside it.
// Not derived: derives would bound `E` instead of its record.
pub struct Expanded<E: Entity, M> {
    pub record: Record<E>,
    pub metadata: M,
}

impl<'r, E, M> FromRow<'r, PgRow> for Expanded<E, M>
where
    E: Entity,
    Record<E>: FromRow<'r, PgRow>,
    M: FromRow<'r, PgRow>,
{
    fn from_row(row: &'r PgRow) -> Result<Self, sqlx::Error> {
        Ok(Self {
            record: Record::from_row(row)?,
            metadata: M::from_row(row)?,
        })
    }
}

impl<E: Entity, M> fmt::Debug for Expanded<E, M>
where
    Record<E>: fmt::Debug,
    M: fmt::Debug,
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Expanded")
            .field("record", &self.record)
            .field("metadata", &self.metadata)
            .finish()
    }
}

impl<E: Entity, M> Clone for Expanded<E, M>
where
    Record<E>: Clone,
    M: Clone,
{
    fn clone(&self) -> Self {
        Self {
            record: self.record.clone(),
            metadata: self.metadata.clone(),
        }
    }
}

impl<E: Entity, M> PartialEq for Expanded<E, M>
where
    Record<E>: PartialEq,
    M: PartialEq,
{
    fn eq(&self, other: &Self) -> bool {
        self.record == other.record && self.metadata == other.metadata
    }
}

impl<E: Entity, M> Eq for Expanded<E, M>
where
    Record<E>: Eq,
    M: Eq,
{
}
