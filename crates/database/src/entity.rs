use struct_patch::Patch;

use crate::types::ValueError;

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

/// Applies a patch to an entity by value.
pub trait Apply<E> {
    fn apply(self, entity: E) -> E;
}

impl<E, P> Apply<E> for P
where
    E: Patch<P>,
{
    fn apply(self, mut entity: E) -> E {
        Patch::apply(&mut entity, self);

        entity
    }
}

/// An entity whose whole invariants have been checked. Only [`Entity::validate`] builds one, including when
/// deserializing it with the `serde` feature.
#[derive(Debug)]
pub struct Validated<E> {
    entity: E,
}

impl<E> Validated<E> {
    pub(crate) fn new(entity: E) -> Self {
        Self { entity }
    }

    /// Borrows the checked entity.
    pub fn get(&self) -> &E {
        &self.entity
    }

    /// Takes the checked entity out of this persistence token.
    pub fn into_inner(self) -> E {
        self.entity
    }
}

#[cfg(feature = "serde")]
impl<'de, E> serde::Deserialize<'de> for Validated<E>
where
    E: Entity + serde::Deserialize<'de>,
{
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        E::deserialize(deserializer)?
            .validate()
            .map_err(serde::de::Error::custom)
    }
}
