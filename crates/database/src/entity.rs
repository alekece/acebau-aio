use std::future::Future;

use derive_more::Deref;

use crate::{Error, Record, Repository, Transaction};

/// A value the database identifies.
pub trait Identity {
    /// The identifier the database gives it.
    type Id;
}

/// A database entity, what creates it and the patch that changes it.
pub trait Entity: Identity<Id: Copy + PartialEq + Send + Sync> + Apply + Clone + Send + Sync + 'static {
    /// Related data required to validate this entity for a write.
    type Context: Default + Send + Sync;
    /// What creates one: usually the entity itself once checked, or what a client sends that the repository
    /// completes, such as a term given by name.
    type New: NewEntity<Self> + Send + Sync + 'static;
    /// What an update releases for cleanup after the transaction commits.
    type Effect: Send;

    /// Checks the complete entity against its context before it can be persisted.
    fn validate(self, _: &Self::Context) -> Result<Validated<Self>, Error>
    where
        Self: Sized,
    {
        Ok(Validated::new(self))
    }
}

/// Changes to a stored entity. Named references are resolved in the same transaction as the update.
pub trait Apply: Sized {
    /// The fields that may change.
    type Patch: Send;
    fn apply(
        self,
        patch: Self::Patch,
        transaction: &mut Transaction<'_>,
    ) -> impl Future<Output = Result<Self, Error>> + Send;
}

/// Input that supplies a validated row and any records to add with it.
pub trait NewEntity<E: Entity>: Sync {
    fn insert_into<C: Repository<E>>(
        &self,
        connection: &mut C,
    ) -> impl Future<Output = Result<Record<E>, Error>> + Send;
}

impl<E: Entity> NewEntity<E> for Validated<E> {
    fn insert_into<C: Repository<E>>(
        &self,
        connection: &mut C,
    ) -> impl Future<Output = Result<Record<E>, Error>> + Send {
        Repository::<E>::insert(connection, self.clone())
    }
}

/// An entity checked against its validation context. Only an entity with unit context can be deserialized as validated.
#[derive(Debug, Clone, Deref)]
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
    E: Entity<Context = ()> + serde::Deserialize<'de>,
{
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        E::deserialize(deserializer)?
            .validate(&())
            .map_err(serde::de::Error::custom)
    }
}
