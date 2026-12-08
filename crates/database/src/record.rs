use sqlx::FromRow;

/// A stored domain value with the identifier the database gave it. Serialized as the value's fields next to `id`.
#[derive(Debug, Clone, PartialEq, Eq, FromRow)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Record<T> {
    pub id: i64,
    #[sqlx(flatten)]
    #[cfg_attr(feature = "serde", serde(flatten))]
    pub data: T,
}

impl<T> Record<T> {
    /// The record with its value turned by `transform`, such as a stored machine into the machine as it is shown.
    pub fn map<U>(self, transform: impl FnOnce(T) -> U) -> Record<U> {
        Record {
            id: self.id,
            data: transform(self.data),
        }
    }
}

#[cfg(feature = "utoipa")]
mod utoipa_impls {
    use std::borrow::Cow;

    use utoipa::{
        PartialSchema, ToSchema,
        openapi::{AllOfBuilder, ObjectBuilder, Ref, RefOr, schema::Schema},
    };

    use super::Record;

    impl<T: ToSchema> PartialSchema for Record<T> {
        fn schema() -> RefOr<Schema> {
            let id = ObjectBuilder::new().property("id", i64::schema()).required("id");

            AllOfBuilder::new()
                .item(Ref::from_schema_name(T::name()))
                .item(id)
                .into()
        }
    }

    /// Named after the stored type, such as `EnvironmentRecord`.
    impl<T: ToSchema> ToSchema for Record<T> {
        fn name() -> Cow<'static, str> {
            Cow::Owned(format!("{}Record", T::name()))
        }

        fn schemas(schemas: &mut Vec<(String, RefOr<Schema>)>) {
            schemas.push((T::name().into_owned(), T::schema()));
            T::schemas(schemas);
        }
    }
}
