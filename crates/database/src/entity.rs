use std::future::Future;

use derive_more::Deref;

use crate::{Error, Record, Repository};

/// A value the database identifies.
pub trait Identity {
    /// The identifier the database gives it.
    type Id;
}

/// A database entity, what creates it and the patch that changes it.
pub trait Entity: Identity<Id: Copy + PartialEq + Send + Sync> + Clone + Send + Sync + 'static {
    /// The underlying PostgreSQL table.
    const TABLE: &'static str;
    /// The fields that can be changed by a patch.
    type Patch: Send + Into<FieldPatch<Self, Self::Patch>>;
    /// Related data required to validate this entity for a write.
    type Context: Default + Send + Sync;
    /// What creates one: usually the entity itself once checked, or what a client sends that the repository
    /// completes, such as a term given by name.
    type New: NewEntity<Self> + Send + Sync + 'static;

    /// Checks the complete entity against its context before it can be persisted.
    fn validate(self, _: &Self::Context) -> Result<Validated<Self>, Error>
    where
        Self: Sized,
    {
        Ok(Validated::new(self))
    }
}

/// The field changes in a patch once any references given by name have been resolved.
pub struct FieldPatch<E, P> {
    patch: P,
    fields: fn(E, P) -> Result<E, Error>,
}

impl<E, P> FieldPatch<E, P> {
    /// Field changes with a domain-specific result, such as a recipe line refusing a patch for another kind of element.
    pub fn new(patch: P, fields: fn(E, P) -> Result<E, Error>) -> Self {
        Self { patch, fields }
    }

    pub(crate) fn on(self, row: E) -> Result<E, Error> {
        (self.fields)(row, self.patch)
    }
}

impl<E: for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow> + struct_patch::Patch<P>, P> From<P> for FieldPatch<E, P> {
    fn from(patch: P) -> Self {
        Self::new(patch, |mut row, patch| {
            struct_patch::Patch::apply(&mut row, patch);
            Ok(row)
        })
    }
}

/// Input that supplies a validated row and any records to add with it.
pub trait NewEntity<E: Entity>: Sync {
    fn insert_into<C: Repository<E>>(
        &self,
        connection: &mut C,
    ) -> impl Future<Output = Result<Record<E>, Error>> + Send;
}

impl<E: Entity + for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>> NewEntity<E> for Validated<E> {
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
            .validate(&Default::default())
            .map_err(serde::de::Error::custom)
    }
}
