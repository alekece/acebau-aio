//! Attributes products take their options from, such as Couleur, and their ordered values, each with a code for SKUs.

use std::{collections::HashSet, num::NonZeroUsize};

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use sqlx::{
    FromRow, Postgres,
    postgres::{PgArguments, PgRow},
    query::QueryAs,
};

use crate::{
    Connection, Entity, Error, Executor, Expandable, Expanded, Identity, ReadOnlyRepository, Record, Repository,
    SqlCompat, Validated,
    types::{Code, NonBlank, Shade},
};

/// Why an attribute value breaks a rule of its attribute.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum AttributeValueError {
    /// Only the values of a colour attribute have a shade.
    #[error("the attribute gives its values no shade")]
    UnexpectedShade,
}

/// The identifier of an attribute.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, sqlx::Type)]
#[sqlx(transparent)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(transparent))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct AttributeId(pub i64);

/// What the values of an attribute are.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, sqlx::Type)]
#[sqlx(type_name = "attribute_kind", rename_all = "snake_case")]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "snake_case"))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema), schema(rename_all = "snake_case"))]
pub enum AttributeKind {
    /// Values named in text, such as sizes.
    Text,
    /// Colours, each value with its shade.
    Colour,
}

/// An attribute products take their options from, such as Couleur. Products point to it, so renaming it renames it
/// wherever it is used.
#[derive(Debug, Clone, PartialEq, Eq, FromRow)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct Attribute {
    /// Unique among attributes.
    pub name: NonBlank,
    /// Set when the attribute is created, and kept.
    pub kind: AttributeKind,
}

/// The fields of an attribute that a client may change.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Deserialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct AttributePatch {
    /// Unique among attributes.
    #[cfg_attr(
        feature = "serde",
        serde(default, deserialize_with = "::serde_with::rust::unwrap_or_skip::deserialize")
    )]
    #[cfg_attr(feature = "utoipa", schema(nullable = false))]
    pub name: Option<NonBlank>,
}

/// How many items use an attribute or an attribute value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, FromRow)]
pub struct AttributeMetadata {
    #[sqlx(try_from = "i64")]
    pub uses: u64,
}

/// The identifier of an attribute value, which no value of another attribute shares.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, sqlx::Type)]
#[sqlx(transparent)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(transparent))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct AttributeValueId(pub i64);

/// A value of an attribute, such as Café of Couleur. Products point to it, so renaming it renames it wherever it is
/// used.
#[derive(Debug, Clone, PartialEq, Eq, FromRow)]
pub struct AttributeValue {
    /// The attribute it is a value of.
    pub attribute_id: AttributeId,
    /// Unique among its attribute's values.
    pub name: NonBlank,
    /// Its code for SKUs, unique among its attribute's values.
    pub code: Code,
    /// Its colour, only for a value of a colour attribute.
    pub shade: Option<Shade>,
}

/// What creates a value of an attribute: one without a code gets one made from its name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewAttributeValue {
    /// The attribute it is a value of.
    pub attribute_id: AttributeId,
    /// Unique among its attribute's values.
    pub name: NonBlank,
    /// Its code for SKUs, unique among its attribute's values.
    pub code: Option<Code>,
    /// Its colour, only for a value of a colour attribute.
    pub shade: Option<Shade>,
}

/// The fields of an attribute value that a client may change.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Deserialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct AttributeValuePatch {
    /// Unique among its attribute's values.
    #[cfg_attr(
        feature = "serde",
        serde(default, deserialize_with = "::serde_with::rust::unwrap_or_skip::deserialize")
    )]
    #[cfg_attr(feature = "utoipa", schema(nullable = false))]
    pub name: Option<NonBlank>,
    /// Its code for SKUs, unique among its attribute's values.
    #[cfg_attr(
        feature = "serde",
        serde(default, deserialize_with = "::serde_with::rust::unwrap_or_skip::deserialize")
    )]
    #[cfg_attr(feature = "utoipa", schema(nullable = false))]
    pub code: Option<Code>,
    /// Its colour, only for a value of a colour attribute; `null` clears it.
    #[cfg_attr(feature = "serde", serde(default, with = "::serde_with::rust::double_option"))]
    #[cfg_attr(feature = "utoipa", schema(value_type = Option<Shade>, nullable = true))]
    pub shade: Option<Option<Shade>>,
}

/// Which attribute values to find: every one, or only those of an attribute.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct AttributeValueFilter {
    pub attribute_id: Option<AttributeId>,
}

impl Attribute {
    /// The query reading the attributes as `O`, only those of `ids` when set, and at most `size` of them from the
    /// `offset`-th when set, ordered by name, each with its identifier and how many items use it.
    fn query<'q, O>(
        ids: Option<&'q [AttributeId]>,
        offset: usize,
        size: Option<NonZeroUsize>,
    ) -> QueryAs<'q, Postgres, O, PgArguments>
    where
        O: for<'r> FromRow<'r, PgRow>,
    {
        sqlx::query_as(
            "SELECT id, name, kind, 0::bigint AS uses FROM attributes WHERE ($1::bigint[] IS NULL OR id = ANY($1)) \
             ORDER BY name LIMIT $2 OFFSET $3",
        )
        .bind(ids)
        .bind(size.map(|size| size.get().to_sql()))
        .bind(offset.to_sql())
    }
}

impl AttributeValue {
    /// Checks that the value has a shade only when its attribute, of kind `kind`, gives one. Fails with
    /// [`AttributeValueError::UnexpectedShade`] otherwise.
    fn check(&self, kind: AttributeKind) -> Result<(), Error> {
        if self.shade.is_some() && kind != AttributeKind::Colour {
            return Err(AttributeValueError::UnexpectedShade.into());
        }

        Ok(())
    }

    /// The query reading the attribute values as `O`, only those of `filter`, of `ids` when set, and at most `size`
    /// of them from the `offset`-th when set, each attribute's values in their order, each with its identifier and
    /// how many items use it.
    fn query<'q, O>(
        filter: AttributeValueFilter,
        ids: Option<&'q [AttributeValueId]>,
        offset: usize,
        size: Option<NonZeroUsize>,
    ) -> QueryAs<'q, Postgres, O, PgArguments>
    where
        O: for<'r> FromRow<'r, PgRow>,
    {
        sqlx::query_as(
            "SELECT id, attribute_id, name, code, shade, 0::bigint AS uses FROM attribute_values \
             WHERE ($1::bigint IS NULL OR attribute_id = $1) AND ($2::bigint[] IS NULL OR id = ANY($2)) \
             ORDER BY attribute_id, position, id LIMIT $3 OFFSET $4",
        )
        .bind(filter.attribute_id)
        .bind(ids)
        .bind(size.map(|size| size.get().to_sql()))
        .bind(offset.to_sql())
    }
}

impl Identity for Attribute {
    type Id = AttributeId;
}

impl Expandable for Attribute {
    type Metadata = AttributeMetadata;
}

impl Entity for Attribute {
    type New = Validated<Self>;
    type Patch = AttributePatch;
}

impl Identity for AttributeValue {
    type Id = AttributeValueId;
}

impl Expandable for AttributeValue {
    type Metadata = AttributeMetadata;
}

impl Entity for AttributeValue {
    type New = NewAttributeValue;
    type Patch = AttributeValuePatch;
}

impl<C: Connection> ReadOnlyRepository<Attribute> for C {
    type Filter = ();

    async fn find(&mut self, (): ()) -> Result<Vec<Record<Attribute>>, Error> {
        Ok(Attribute::query(None, 0, None).fetch_all(self.executor()).await?)
    }

    async fn fetch_by_id(&mut self, id: AttributeId) -> Result<Record<Attribute>, Error> {
        Attribute::query(Some(&[id]), 0, None)
            .fetch_optional(self.executor())
            .await?
            .ok_or(Error::NotFound)
    }

    async fn fetch_many(&mut self, ids: &[AttributeId]) -> Result<Vec<Record<Attribute>>, Error> {
        Ok(Attribute::query(Some(ids), 0, None).fetch_all(self.executor()).await?)
    }

    async fn count(&mut self) -> Result<usize, Error> {
        let count = sqlx::query_scalar("SELECT count(*) FROM attributes")
            .fetch_one(self.executor())
            .await?;

        usize::from_sql(count)
    }

    async fn fetch_scan(&mut self, offset: usize, size: NonZeroUsize) -> Result<Vec<Record<Attribute>>, Error> {
        Ok(Attribute::query(None, offset, Some(size))
            .fetch_all(self.executor())
            .await?)
    }
}

impl<C: Connection> ReadOnlyRepository<Expanded<Attribute>> for C {
    type Filter = ();

    async fn find(&mut self, (): ()) -> Result<Vec<Record<Expanded<Attribute>>>, Error> {
        Ok(Attribute::query(None, 0, None).fetch_all(self.executor()).await?)
    }

    async fn fetch_by_id(&mut self, id: AttributeId) -> Result<Record<Expanded<Attribute>>, Error> {
        Attribute::query(Some(&[id]), 0, None)
            .fetch_optional(self.executor())
            .await?
            .ok_or(Error::NotFound)
    }

    async fn fetch_many(&mut self, ids: &[AttributeId]) -> Result<Vec<Record<Expanded<Attribute>>>, Error> {
        Ok(Attribute::query(Some(ids), 0, None).fetch_all(self.executor()).await?)
    }

    async fn count(&mut self) -> Result<usize, Error> {
        ReadOnlyRepository::<Attribute>::count(self).await
    }

    async fn fetch_scan(
        &mut self,
        offset: usize,
        size: NonZeroUsize,
    ) -> Result<Vec<Record<Expanded<Attribute>>>, Error> {
        Ok(Attribute::query(None, offset, Some(size))
            .fetch_all(self.executor())
            .await?)
    }
}

impl<C: Connection> Repository<Attribute> for C {
    async fn insert(&mut self, new: &Validated<Attribute>) -> Result<Record<Attribute>, Error> {
        let attribute: &Attribute = new;

        let id = sqlx::query_scalar("INSERT INTO attributes (name, kind) VALUES ($1, $2) RETURNING id")
            .bind(&attribute.name)
            .bind(attribute.kind)
            .fetch_one(self.executor())
            .await?;

        Ok(Record {
            id,
            data: attribute.clone(),
        })
    }

    async fn update(&mut self, id: AttributeId, patch: AttributePatch) -> Result<Record<Attribute>, Error> {
        let mut transaction = self.begin().await?;

        let stored: Record<Attribute> =
            sqlx::query_as("SELECT id, name, kind FROM attributes WHERE id = $1 FOR UPDATE")
                .bind(id)
                .fetch_optional(transaction.executor())
                .await?
                .ok_or(Error::NotFound)?;

        let attribute = Attribute {
            name: patch.name.unwrap_or(stored.data.name),
            ..stored.data
        }
        .validate()?;

        sqlx::query("UPDATE attributes SET name = $2 WHERE id = $1")
            .bind(id)
            .bind(&attribute.name)
            .execute(transaction.executor())
            .await?;

        transaction.commit().await?;

        Ok(Record {
            id,
            data: attribute.into_inner(),
        })
    }

    /// Deletes the attribute and its values for good. Fails with [`Error::NotFound`] when it does not exist.
    async fn delete(&mut self, id: AttributeId) -> Result<(), Error> {
        let result = sqlx::query("DELETE FROM attributes WHERE id = $1")
            .bind(id)
            .execute(self.executor())
            .await?;

        if result.rows_affected() == 0 {
            return Err(Error::NotFound);
        }

        Ok(())
    }
}

impl<C: Connection> ReadOnlyRepository<AttributeValue> for C {
    type Filter = AttributeValueFilter;

    async fn find(&mut self, filter: AttributeValueFilter) -> Result<Vec<Record<AttributeValue>>, Error> {
        Ok(AttributeValue::query(filter, None, 0, None)
            .fetch_all(self.executor())
            .await?)
    }

    async fn fetch_by_id(&mut self, id: AttributeValueId) -> Result<Record<AttributeValue>, Error> {
        AttributeValue::query(AttributeValueFilter::default(), Some(&[id]), 0, None)
            .fetch_optional(self.executor())
            .await?
            .ok_or(Error::NotFound)
    }

    async fn fetch_many(&mut self, ids: &[AttributeValueId]) -> Result<Vec<Record<AttributeValue>>, Error> {
        Ok(
            AttributeValue::query(AttributeValueFilter::default(), Some(ids), 0, None)
                .fetch_all(self.executor())
                .await?,
        )
    }

    async fn count(&mut self) -> Result<usize, Error> {
        let count = sqlx::query_scalar("SELECT count(*) FROM attribute_values")
            .fetch_one(self.executor())
            .await?;

        usize::from_sql(count)
    }

    async fn fetch_scan(&mut self, offset: usize, size: NonZeroUsize) -> Result<Vec<Record<AttributeValue>>, Error> {
        Ok(
            AttributeValue::query(AttributeValueFilter::default(), None, offset, Some(size))
                .fetch_all(self.executor())
                .await?,
        )
    }
}

impl<C: Connection> ReadOnlyRepository<Expanded<AttributeValue>> for C {
    type Filter = AttributeValueFilter;

    async fn find(&mut self, filter: AttributeValueFilter) -> Result<Vec<Record<Expanded<AttributeValue>>>, Error> {
        Ok(AttributeValue::query(filter, None, 0, None)
            .fetch_all(self.executor())
            .await?)
    }

    async fn fetch_by_id(&mut self, id: AttributeValueId) -> Result<Record<Expanded<AttributeValue>>, Error> {
        AttributeValue::query(AttributeValueFilter::default(), Some(&[id]), 0, None)
            .fetch_optional(self.executor())
            .await?
            .ok_or(Error::NotFound)
    }

    async fn fetch_many(&mut self, ids: &[AttributeValueId]) -> Result<Vec<Record<Expanded<AttributeValue>>>, Error> {
        Ok(
            AttributeValue::query(AttributeValueFilter::default(), Some(ids), 0, None)
                .fetch_all(self.executor())
                .await?,
        )
    }

    async fn count(&mut self) -> Result<usize, Error> {
        ReadOnlyRepository::<AttributeValue>::count(self).await
    }

    async fn fetch_scan(
        &mut self,
        offset: usize,
        size: NonZeroUsize,
    ) -> Result<Vec<Record<Expanded<AttributeValue>>>, Error> {
        Ok(
            AttributeValue::query(AttributeValueFilter::default(), None, offset, Some(size))
                .fetch_all(self.executor())
                .await?,
        )
    }
}

impl<C: Connection> Repository<AttributeValue> for C {
    /// Stores a new value after its attribute's other values, coded from its name when it has no code. Fails with
    /// [`Error::NotFound`] when its attribute does not exist, [`Error::InvalidValue`] when it has a shade but its
    /// attribute is not a colour one or its name cannot make a code, and [`Error::UniqueViolation`] when another
    /// value of its attribute has its name or code.
    async fn insert(&mut self, new: &NewAttributeValue) -> Result<Record<AttributeValue>, Error> {
        let mut transaction = self.begin().await?;

        // Locking the attribute lets one value at a time take a code and a position among its values.
        let kind = sqlx::query_scalar("SELECT kind FROM attributes WHERE id = $1 FOR UPDATE")
            .bind(new.attribute_id)
            .fetch_optional(transaction.executor())
            .await?
            .ok_or(Error::NotFound)?;

        let code = match &new.code {
            Some(code) => code.clone(),
            None => {
                let taken: HashSet<Code> =
                    sqlx::query_scalar("SELECT code FROM attribute_values WHERE attribute_id = $1")
                        .bind(new.attribute_id)
                        .fetch_all(transaction.executor())
                        .await?
                        .into_iter()
                        .collect();

                Code::abbreviate_words(&new.name, &taken)?
            }
        };

        let value = AttributeValue {
            attribute_id: new.attribute_id,
            name: new.name.clone(),
            code,
            shade: new.shade.clone(),
        };

        value.check(kind)?;

        let id = sqlx::query_scalar(
            "INSERT INTO attribute_values (attribute_id, position, name, code, shade) VALUES ($1, \
             (SELECT coalesce(max(position), 0) + 1 FROM attribute_values WHERE attribute_id = $1), $2, $3, $4) \
             RETURNING id",
        )
        .bind(value.attribute_id)
        .bind(&value.name)
        .bind(&value.code)
        .bind(&value.shade)
        .fetch_one(transaction.executor())
        .await?;

        transaction.commit().await?;

        Ok(Record { id, data: value })
    }

    /// Changes the fields of the value `id` that `patch` holds and keeps the others. Fails with [`Error::NotFound`]
    /// when it does not exist, [`Error::InvalidValue`] when it would have a shade but its attribute is not a colour
    /// one, and [`Error::UniqueViolation`] when another value of its attribute has its name or code.
    async fn update(
        &mut self,
        id: AttributeValueId,
        patch: AttributeValuePatch,
    ) -> Result<Record<AttributeValue>, Error> {
        let mut transaction = self.begin().await?;

        let stored: Record<AttributeValue> =
            sqlx::query_as("SELECT id, attribute_id, name, code, shade FROM attribute_values WHERE id = $1 FOR UPDATE")
                .bind(id)
                .fetch_optional(transaction.executor())
                .await?
                .ok_or(Error::NotFound)?;

        let kind = sqlx::query_scalar("SELECT kind FROM attributes WHERE id = $1")
            .bind(stored.data.attribute_id)
            .fetch_one(transaction.executor())
            .await?;

        let value = AttributeValue {
            attribute_id: stored.data.attribute_id,
            name: patch.name.unwrap_or(stored.data.name),
            code: patch.code.unwrap_or(stored.data.code),
            shade: patch.shade.unwrap_or(stored.data.shade),
        };

        value.check(kind)?;

        sqlx::query("UPDATE attribute_values SET name = $2, code = $3, shade = $4 WHERE id = $1")
            .bind(id)
            .bind(&value.name)
            .bind(&value.code)
            .bind(&value.shade)
            .execute(transaction.executor())
            .await?;

        transaction.commit().await?;

        Ok(Record { id, data: value })
    }

    async fn delete(&mut self, id: AttributeValueId) -> Result<(), Error> {
        let result = sqlx::query("DELETE FROM attribute_values WHERE id = $1")
            .bind(id)
            .execute(self.executor())
            .await?;

        if result.rows_affected() == 0 {
            return Err(Error::NotFound);
        }

        Ok(())
    }
}
