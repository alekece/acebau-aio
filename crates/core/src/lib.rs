//! The business rules of the Acebau back office: the environments machines run in, and later their models and
//! the machines themselves.
//!
//! Each field is a type that holds only valid values, checked when it is built or deserialized with the `serde`
//! feature. The `sqlx` feature reads and writes them in PostgreSQL, whose constraints keep stored values valid.

mod environment;
mod value;

use struct_patch::Patch;

pub use crate::{
    environment::{Environment, EnvironmentId, EnvironmentPatch, Utilization},
    value::{Name, NonNegative, ValueError, deserialize_present},
};

/// A database entity and the patch that changes it.
pub trait Entity: Patch<Self::Patch> {
    /// The OpenAPI name of the entity's stored record.
    const RECORD_NAME: &'static str;
    /// The identifier the database gives an entity.
    type Id;
    /// The fields that a client may change.
    type Patch;

    /// Validates this entity, then wraps it for persistence.
    fn validate(self) -> Result<Validated<Self>, ValueError>
    where
        Self: Sized,
    {
        self.check()?;

        Ok(Validated { entity: self })
    }

    /// Applies `patch`, validates the whole entity and wraps it for persistence.
    fn patch(mut self, patch: Self::Patch) -> Result<Validated<Self>, ValueError>
    where
        Self: Sized,
    {
        Patch::apply(&mut self, patch);

        self.validate()
    }

    /// Validates invariants involving the whole entity.
    fn check(&self) -> Result<(), ValueError> {
        Ok(())
    }
}

/// An entity whose whole invariants have been checked.
pub struct Validated<E> {
    entity: E,
}

impl<E> Validated<E> {
    /// Borrows the checked entity.
    pub fn get(&self) -> &E {
        &self.entity
    }

    /// Takes the checked entity out of this persistence token.
    pub fn into_inner(self) -> E {
        self.entity
    }
}

/// A stored entity, exposing its identifier beside the flattened data.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Record<E: Entity> {
    pub id: E::Id,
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
    E: Entity + utoipa::PartialSchema,
    E::Id: utoipa::PartialSchema,
{
    fn name() -> std::borrow::Cow<'static, str> {
        std::borrow::Cow::Borrowed(E::RECORD_NAME)
    }
}
