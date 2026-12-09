use struct_patch::Patch;

use crate::{models::Validated, types::ValueError};

/// A database entity and the patch that changes it.
pub trait Entity: Patch<Self::Patch> {
    /// The identifier the database gives an entity.
    type Id;
    /// The fields that a client may change.
    type Patch;

    /// Checks the rules spanning several fields, then wraps this entity for persistence.
    fn validate(self) -> Result<Validated<Self>, ValueError>
    where
        Self: Sized,
    {
        Ok(Validated::new(self))
    }
}
