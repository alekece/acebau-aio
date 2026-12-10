use sqlx::{FromRow, postgres::PgRow};

use crate::{Entity, Identity};

/// An entity read with metadata beside it.
pub trait Expandable: Entity {
    /// What is read beside the entity.
    type Metadata;
}

/// An entity with its metadata, read beside it. It has the entity's identity.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Expanded<E: Expandable> {
    pub entity: E,
    pub metadata: E::Metadata,
}

impl<E: Expandable> Identity for Expanded<E> {
    type Id = E::Id;
}

impl<'r, E> FromRow<'r, PgRow> for Expanded<E>
where
    E: Expandable + FromRow<'r, PgRow>,
    E::Metadata: FromRow<'r, PgRow>,
{
    fn from_row(row: &'r PgRow) -> Result<Self, sqlx::Error> {
        Ok(Self {
            entity: E::from_row(row)?,
            metadata: E::Metadata::from_row(row)?,
        })
    }
}
