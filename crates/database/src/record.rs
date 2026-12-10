use std::collections::BTreeSet;

use derive_more::Deref;

use crate::{Error, entity::Identity};

/// A stored value, exposing its identifier beside the flattened data, whose methods it lends. Its OpenAPI schema is
/// named after the value's, followed by `Record`.
#[derive(Debug, Clone, PartialEq, Eq, Deref, sqlx::FromRow)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Record<E: Identity> {
    pub id: E::Id,
    #[deref]
    #[sqlx(flatten)]
    #[cfg_attr(feature = "serde", serde(flatten))]
    pub data: E,
}

impl<E: Identity> Record<E> {
    /// `records` when they are the unique values named by `ids`, in identifier order. Fails with
    /// [`Error::NotFound`] when one is missing.
    pub(crate) fn every_of(records: Vec<Self>, ids: &[E::Id]) -> Result<Vec<Self>, Error>
    where
        E::Id: Ord,
    {
        if records.len() < ids.iter().collect::<BTreeSet<_>>().len() {
            return Err(Error::NotFound);
        }

        Ok(records)
    }
}

#[cfg(feature = "utoipa")]
impl<E> utoipa::PartialSchema for Record<E>
where
    E: Identity + utoipa::PartialSchema,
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
    E: Identity + utoipa::ToSchema,
    E::Id: utoipa::PartialSchema,
{
    fn name() -> std::borrow::Cow<'static, str> {
        format!("{}Record", E::name()).into()
    }
}
