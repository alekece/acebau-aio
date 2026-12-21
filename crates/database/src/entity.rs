use derive_more::Deref;
use sqlx::{
    Decode, Encode, FromRow, Postgres, Type,
    postgres::{PgHasArrayType, PgRow},
};
use struct_patch::Patch;

use crate::{Error, Record};

/// A value the database identifies.
pub trait Identity: for<'r> FromRow<'r, PgRow> + Send + Sync + Unpin {
    /// The identifier the database gives it.
    type Id: Copy
        + Send
        + Sync
        + Unpin
        + for<'q> Encode<'q, Postgres>
        + for<'r> Decode<'r, Postgres>
        + Type<Postgres>
        + PgHasArrayType;
    /// The table holding this value's records.
    const TABLE: &'static str;
    /// The SQL `ORDER BY` clause giving this value's natural order within [`Self::TABLE`]; defaults to `id`.
    const ORDER_BY: &'static str = "id";
}

/// A database entity, what creates it and the patch that changes it.
pub trait Entity: Identity + TryPatch<Self::Patch> {
    /// The facts needed to check the entity before persistence.
    type Context: Default + Send + Sync;
    /// What creates one: usually the entity itself once checked, or what a client sends that the repository
    /// completes, such as a term given by name.
    type New;
    /// The fields that a client may change.
    type Patch: Send;

    /// Checks the rules spanning several fields, then wraps this entity for persistence.
    fn validate(self, _: &Self::Context) -> Result<Validated<Self>, Error>
    where
        Self: Sized,
    {
        Ok(Validated::new(self))
    }
}

/// An entity that can be created from an existing record.
pub trait CopyFrom: Entity + Sized {
    /// What to keep or change in the copy.
    type Options: Send;

    /// The input for inserting a copy of `source`, subject to the same checks as any new record.
    fn copy_from(source: Record<Self>, options: Self::Options) -> Self::New;
}

/// Applies a patch that may not fit the value, such as a field the value's kind cannot hold.
pub trait TryPatch<P> {
    /// Applies `patch`, or fails and leaves the value as it is when the patch cannot fit it.
    fn try_apply(&mut self, patch: P) -> Result<(), Error>;
}

/// A patch that fits every value never fails.
impl<T: Patch<P>, P> TryPatch<P> for T {
    fn try_apply(&mut self, patch: P) -> Result<(), Error> {
        self.apply(patch);

        Ok(())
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
    E: Entity<Context = ()> + serde::Deserialize<'de>,
{
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        E::deserialize(deserializer)?
            .validate(&Default::default())
            .map_err(serde::de::Error::custom)
    }
}
