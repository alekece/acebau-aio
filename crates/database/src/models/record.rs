use crate::models::Entity;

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
