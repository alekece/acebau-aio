use sqlx::{FromRow, postgres::PgRow};

use crate::{Entity, Identity};

/// An entity read with metadata beside it.
pub trait Expandable: Entity {
    /// What is read beside the entity.
    type Metadata;
}

/// An entity with metadata `M`, read beside it. It has the entity's identity.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Expanded<E, M> {
    pub entity: E,
    pub metadata: M,
}

impl<E: Identity, M> Identity for Expanded<E, M> {
    type Id = E::Id;
}

impl<'r, E, M> FromRow<'r, PgRow> for Expanded<E, M>
where
    E: FromRow<'r, PgRow>,
    M: FromRow<'r, PgRow>,
{
    fn from_row(row: &'r PgRow) -> Result<Self, sqlx::Error> {
        Ok(Self {
            entity: E::from_row(row)?,
            metadata: M::from_row(row)?,
        })
    }
}
