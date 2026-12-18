use derive_more::Deref;
use struct_patch::Patch;

use crate::Error;

/// A value the database identifies.
pub trait Identity {
    /// The identifier the database gives it.
    type Id;
}

/// A database entity, what creates it and the patch that changes it.
pub trait Entity: Identity {
    /// What creates one: usually the entity itself once checked, or what a client sends that the repository
    /// completes, such as a term given by name.
    type New: 'static;
    /// The fields that a client may change.
    type Patch;

    /// Checks the rules spanning several fields, then wraps this entity for persistence.
    fn validate(self) -> Result<Validated<Self>, Error>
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
#[derive(Debug, Deref)]
pub struct Validated<E> {
    inner: E,
}

impl<E> Validated<E> {
    pub(crate) fn new(inner: E) -> Self {
        Self { inner }
    }

    /// Takes the checked entity out of this persistence token.
    pub fn into_inner(self) -> E {
        self.inner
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
