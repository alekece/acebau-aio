#[cfg(feature = "serde")]
use crate::models::Entity;

/// An entity whose whole invariants have been checked. Only [`Entity::validate`](crate::models::Entity::validate)
/// builds one, including when deserializing it with the `serde` feature.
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
