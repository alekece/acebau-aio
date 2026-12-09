//! The records the database stores: environments for now, and later models and machines.
//!
//! Each field is a type that holds only valid values, checked when it is built or deserialized with the `serde`
//! feature. Database constraints keep stored values valid, so records are read without being checked again.

mod environment;

use struct_patch::Patch;

pub use crate::models::environment::{Environment, EnvironmentId, EnvironmentPatch};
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

/// A stored entity, exposing its identifier beside the flattened data. Its OpenAPI schema is named after the
/// entity's, followed by `Record`.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Record<E: Entity> {
    pub id: E::Id,
    #[sqlx(flatten)]
    #[cfg_attr(feature = "serde", serde(flatten))]
    pub data: E,
}

#[cfg(feature = "utoipa")]
impl<E> utoipa::PartialSchema for Record<E>
where
    E: Entity + utoipa::PartialSchema,
    E::Id: utoipa::PartialSchema,
{
    fn schema() -> utoipa::openapi::RefOr<utoipa::openapi::schema::Schema> {
        use utoipa::openapi::schema::{AllOfBuilder, ObjectBuilder};

        AllOfBuilder::new()
            .item(E::schema())
            .item(ObjectBuilder::new().property("id", E::Id::schema()).required("id"))
            .into()
    }
}

#[cfg(feature = "utoipa")]
impl<E> utoipa::ToSchema for Record<E>
where
    E: Entity + utoipa::ToSchema,
    E::Id: utoipa::PartialSchema,
{
    fn name() -> std::borrow::Cow<'static, str> {
        format!("{}Record", E::name()).into()
    }
}
