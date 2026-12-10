//! The values of the lists fields pick from, such as collections, and their PostgreSQL storage.

use std::{collections::HashSet, num::NonZeroUsize};

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use sqlx::{
    Decode, FromRow, Postgres, Row,
    error::BoxDynError,
    postgres::{PgArguments, PgRow, PgTypeInfo, PgValueRef},
    query::QueryAs,
};
use struct_patch::Patch;

use crate::{
    Apply, Entity, Error, Executor, Expandable, Expanded, Identity, ReadOnlyRepository, Record, Repository, SqlCompat,
    Validated, View,
    types::{Code, NonBlank},
};

/// Why a list value breaks one of its own rules.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ListValueError {
    /// Only collections and product categories code their values.
    #[error("the list gives its values no code")]
    UnexpectedCode,
    /// A field takes the values of one list and is given a value of another.
    #[error("the value belongs to another list")]
    OtherList,
}

/// The identifier of a list value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, sqlx::Type)]
#[sqlx(transparent)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(transparent))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct ListValueId(pub i64);

/// A list fields pick from; there is no other.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, sqlx::Type)]
#[sqlx(type_name = "list_kind", rename_all = "snake_case")]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "snake_case"))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema), schema(rename_all = "snake_case"))]
pub enum ListKind {
    /// The collections of products, each value with a code.
    Collection,
    /// The categories of products, each value with a code.
    ProductCategory,
    /// The categories of materials.
    MaterialCategory,
    /// The types of product files, such as a notice.
    FileType,
}

impl ListKind {
    /// Whether the list gives each of its values a code for SKUs.
    pub fn has_codes(self) -> bool {
        matches!(self, Self::Collection | Self::ProductCategory)
    }
}

/// Which list values to find: every one, or only those of a list.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Deserialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::IntoParams), into_params(parameter_in = Query))]
pub struct ListValueFilter {
    /// Only the values of this list.
    pub kind: Option<ListKind>,
}

/// How many items use a list value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ListValueMetadata {
    pub uses: u64,
}

impl FromRow<'_, PgRow> for ListValueMetadata {
    fn from_row(row: &PgRow) -> Result<Self, sqlx::Error> {
        let uses: i64 = row.try_get("uses")?;

        let uses = u64::try_from(uses).map_err(|_| sqlx::Error::Decode("the use count is below 0".into()))?;

        Ok(Self { uses })
    }
}

/// An item using a list value, such as a material of a material category.
#[derive(Debug, Clone, PartialEq, Eq, FromRow)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct ListValueUse {
    /// The kind of item, such as `material`.
    pub item: String,
    /// The item's identifier among the items of its kind.
    pub item_id: i64,
    /// The item's name.
    pub name: String,
}

/// Which uses of list values to find: every one, or only those of a list value.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct ListValueUseFilter {
    /// Only the uses of the list value with this identifier.
    pub list_value_id: Option<ListValueId>,
}

/// The value a field picks in a list: an existing one, or a new one added to the list with the item. Stored and read
/// back as an existing value.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "snake_case"))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub enum ListValueChoice {
    /// The existing value with this identifier.
    Id(ListValueId),
    /// A new value with this name, unique within its list.
    New(NonBlank),
}

impl sqlx::Type<Postgres> for ListValueChoice {
    fn type_info() -> PgTypeInfo {
        <ListValueId as sqlx::Type<Postgres>>::type_info()
    }
}

impl<'r> Decode<'r, Postgres> for ListValueChoice {
    fn decode(value: PgValueRef<'r>) -> Result<Self, BoxDynError> {
        Ok(Self::Id(ListValueId::decode(value)?))
    }
}

/// A value of a list, such as the collection Lumen. Items point to it, so renaming it renames it wherever it is used.
#[derive(Debug, Clone, PartialEq, Eq, Patch, sqlx::FromRow)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
#[patch(attribute(cfg_attr(
    feature = "serde",
    serde_with::apply(
        Option<NonBlank> => #[serde(default, deserialize_with = "::serde_with::rust::unwrap_or_skip::deserialize")],
        Option<Code> => #[serde(default, deserialize_with = "::serde_with::rust::unwrap_or_skip::deserialize")],
    )
)))]
#[patch(attribute(cfg_attr(
    feature = "utoipa",
    serde_with::apply(
        Option<NonBlank> => #[schema(nullable = false)],
        Option<Code> => #[schema(nullable = false)],
    )
)))]
#[patch(attribute(derive(Debug, Default, PartialEq)))]
#[patch(attribute(cfg_attr(feature = "serde", derive(Deserialize))))]
#[patch(attribute(cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))))]
pub struct ListValue {
    /// The list it belongs to, which never changes.
    #[patch(skip)]
    pub kind: ListKind,
    /// Unique within its list.
    pub name: NonBlank,
    /// Its code for SKUs, unique within its list, given only by collections and product categories, which make one
    /// from its name when left out.
    #[cfg_attr(feature = "serde", serde(default))]
    #[patch(skip_wrap)]
    pub code: Option<Code>,
}

/// The values of the lists, with what items naming one need.
pub trait ListValueRepository: Repository<ListValue> {
    /// The identifier of the value `choice` picks in the list `kind`, a new value being added to the list first and
    /// coded as [`Repository::insert`] codes it. Fails with [`ListValueError::OtherList`] when an existing value is of
    /// another list, and as [`Repository::insert`] does. An unknown existing value is left to the caller's foreign key.
    fn choose(
        &mut self,
        kind: ListKind,
        choice: &ListValueChoice,
    ) -> impl Future<Output = Result<ListValueId, Error>> + Send;
}

impl ListValue {
    /// This value, coded from its name among the codes `taken` when its list gives codes and it has none. Fails with
    /// [`crate::types::CodeError::Unabbreviable`] when its name cannot make a code.
    pub fn coded(self, taken: &HashSet<Code>) -> Result<Self, Error> {
        if !self.kind.has_codes() || self.code.is_some() {
            return Ok(self);
        }

        let code = Code::abbreviate(&self.name, taken)?;

        Ok(Self {
            code: Some(code),
            ..self
        })
    }
}

impl Identity for ListValue {
    type Id = ListValueId;
}

impl Expandable for ListValue {
    type Metadata = ListValueMetadata;
}

impl Entity for ListValue {
    type Patch = ListValuePatch;

    /// Rejects a code in a list that gives none.
    fn validate(self) -> Result<Validated<Self>, Error> {
        if self.code.is_some() && !self.kind.has_codes() {
            return Err(ListValueError::UnexpectedCode.into());
        }

        Ok(Validated::new(self))
    }
}

impl Expanded<ListValue> {
    /// The query reading, in their natural order, the list values `filter` keeps, only those of `ids` when set, and
    /// at most `size` of them from the `offset`-th when set, with their uses.
    // Each table pointing to list values adds its count to `uses`.
    fn query<'q>(
        filter: ListValueFilter,
        ids: Option<&'q [ListValueId]>,
        offset: usize,
        size: Option<NonZeroUsize>,
    ) -> QueryAs<'q, Postgres, Record<Self>, PgArguments> {
        sqlx::query_as(
            "SELECT list_values.*, \
             (SELECT count(*) FROM materials WHERE materials.category_id = list_values.id) AS uses \
             FROM list_values \
             WHERE ($1::list_kind IS NULL OR kind = $1) AND ($2::bigint[] IS NULL OR id = ANY($2)) \
             ORDER BY kind, name LIMIT $3 OFFSET $4",
        )
        .bind(filter.kind)
        .bind(ids)
        .bind(size.map(|size| size.get().to_sql()))
        .bind(offset.to_sql())
    }
}

impl<D: Executor> ReadOnlyRepository<ListValue> for D {
    type Filter = ListValueFilter;

    async fn find(&mut self, filter: ListValueFilter) -> Result<Vec<Record<ListValue>>, Error> {
        let records =
            sqlx::query_as("SELECT * FROM list_values WHERE ($1::list_kind IS NULL OR kind = $1) ORDER BY kind, name")
                .bind(filter.kind)
                .fetch_all(self.executor())
                .await?;

        Ok(records)
    }

    async fn fetch_by_id(&mut self, id: ListValueId) -> Result<Record<ListValue>, Error> {
        sqlx::query_as("SELECT * FROM list_values WHERE id = $1")
            .bind(id)
            .fetch_optional(self.executor())
            .await?
            .ok_or(Error::NotFound)
    }

    async fn fetch_many(&mut self, ids: &[ListValueId]) -> Result<Vec<Record<ListValue>>, Error> {
        let records = sqlx::query_as("SELECT * FROM list_values WHERE id = ANY($1) ORDER BY kind, name")
            .bind(ids)
            .fetch_all(self.executor())
            .await?;

        Ok(records)
    }

    async fn count(&mut self) -> Result<usize, Error> {
        let count = sqlx::query_scalar("SELECT count(*) FROM list_values")
            .fetch_one(self.executor())
            .await?;

        usize::from_sql(count)
    }

    async fn fetch_scan(&mut self, offset: usize, size: NonZeroUsize) -> Result<Vec<Record<ListValue>>, Error> {
        let records = sqlx::query_as("SELECT * FROM list_values ORDER BY kind, name LIMIT $1 OFFSET $2")
            .bind(size.get().to_sql())
            .bind(offset.to_sql())
            .fetch_all(self.executor())
            .await?;

        Ok(records)
    }
}

impl<D: Executor> ReadOnlyRepository<Expanded<ListValue>> for D {
    type Filter = ListValueFilter;

    async fn find(&mut self, filter: ListValueFilter) -> Result<Vec<Record<Expanded<ListValue>>>, Error> {
        Ok(Expanded::<ListValue>::query(filter, None, 0, None)
            .fetch_all(self.executor())
            .await?)
    }

    async fn fetch_by_id(&mut self, id: ListValueId) -> Result<Record<Expanded<ListValue>>, Error> {
        Expanded::<ListValue>::query(ListValueFilter::default(), Some(&[id]), 0, None)
            .fetch_optional(self.executor())
            .await?
            .ok_or(Error::NotFound)
    }

    async fn fetch_many(&mut self, ids: &[ListValueId]) -> Result<Vec<Record<Expanded<ListValue>>>, Error> {
        Ok(
            Expanded::<ListValue>::query(ListValueFilter::default(), Some(ids), 0, None)
                .fetch_all(self.executor())
                .await?,
        )
    }

    async fn count(&mut self) -> Result<usize, Error> {
        ReadOnlyRepository::<ListValue>::count(self).await
    }

    async fn fetch_scan(
        &mut self,
        offset: usize,
        size: NonZeroUsize,
    ) -> Result<Vec<Record<Expanded<ListValue>>>, Error> {
        Ok(
            Expanded::<ListValue>::query(ListValueFilter::default(), None, offset, Some(size))
                .fetch_all(self.executor())
                .await?,
        )
    }
}

impl<D: Executor> Repository<ListValue> for D {
    /// Stores a new value, coded from its name when its list gives codes and it has none. Fails with
    /// [`Error::UniqueViolation`] when another value of its list has its name or code.
    async fn insert(&mut self, entity: &Validated<ListValue>) -> Result<Record<ListValue>, Error> {
        let list_value: &ListValue = entity;
        let mut transaction = self.begin().await?;

        let taken: HashSet<Code> =
            sqlx::query_scalar("SELECT code FROM list_values WHERE kind = $1 AND code IS NOT NULL")
                .bind(list_value.kind)
                .fetch_all(transaction.executor())
                .await?
                .into_iter()
                .collect();

        let list_value = list_value.clone().coded(&taken)?;

        let id = sqlx::query_scalar("INSERT INTO list_values (kind, name, code) VALUES ($1, $2, $3) RETURNING id")
            .bind(list_value.kind)
            .bind(&list_value.name)
            .bind(&list_value.code)
            .fetch_one(transaction.executor())
            .await?;

        transaction.commit().await?;

        Ok(Record { id, data: list_value })
    }

    async fn update(&mut self, id: ListValueId, patch: ListValuePatch) -> Result<Record<ListValue>, Error> {
        let mut transaction = self.begin().await?;

        let record: Record<ListValue> = sqlx::query_as("SELECT * FROM list_values WHERE id = $1 FOR UPDATE")
            .bind(id)
            .fetch_optional(transaction.executor())
            .await?
            .ok_or(Error::NotFound)?;

        let validated = patch.apply(record.data).validate()?;
        let list_value: &ListValue = &validated;

        sqlx::query("UPDATE list_values SET name = $2, code = $3 WHERE id = $1")
            .bind(id)
            .bind(&list_value.name)
            .bind(&list_value.code)
            .execute(transaction.executor())
            .await?;

        transaction.commit().await?;

        Ok(Record {
            id,
            data: validated.into_inner(),
        })
    }

    async fn delete(&mut self, id: ListValueId) -> Result<(), Error> {
        let result = sqlx::query("DELETE FROM list_values WHERE id = $1")
            .bind(id)
            .execute(self.executor())
            .await?;

        if result.rows_affected() == 0 {
            return Err(Error::NotFound);
        }

        Ok(())
    }
}

impl<D: Executor> ListValueRepository for D {
    async fn choose(&mut self, kind: ListKind, choice: &ListValueChoice) -> Result<ListValueId, Error> {
        let mut transaction = self.begin().await?;

        let id = match choice {
            ListValueChoice::Id(id) => {
                let stored_kind: Option<ListKind> = sqlx::query_scalar("SELECT kind FROM list_values WHERE id = $1")
                    .bind(id)
                    .fetch_optional(transaction.executor())
                    .await?;

                if stored_kind.is_some_and(|stored_kind| stored_kind != kind) {
                    return Err(ListValueError::OtherList.into());
                }

                *id
            }
            ListValueChoice::New(name) => {
                let list_value = ListValue {
                    kind,
                    name: name.clone(),
                    code: None,
                }
                .validate()?;

                Repository::<ListValue>::insert(&mut transaction, &list_value).await?.id
            }
        };

        transaction.commit().await?;

        Ok(id)
    }
}

impl<D: Executor> View<ListValueUse> for D {
    type Filter = ListValueUseFilter;

    // Each table pointing to list values adds its items here.
    async fn find(&mut self, filter: ListValueUseFilter) -> Result<Vec<ListValueUse>, Error> {
        let uses = sqlx::query_as(
            "SELECT 'material' AS item, id AS item_id, name FROM materials \
             WHERE category_id IS NOT NULL AND ($1::bigint IS NULL OR category_id = $1) \
             ORDER BY item, name",
        )
        .bind(filter.list_value_id)
        .fetch_all(self.executor())
        .await?;

        Ok(uses)
    }
}

#[cfg(test)]
mod tests {
    use sqlx::PgPool;

    use super::*;
    use crate::{Database, PageQuery};

    fn list_value(kind: ListKind, code: Option<&str>) -> ListValue {
        ListValue {
            kind,
            name: NonBlank::new("Lumen").unwrap(),
            code: code.map(|code| Code::new(code).unwrap()),
        }
    }

    #[test]
    fn only_collections_and_product_categories_code_their_values() {
        assert!(list_value(ListKind::Collection, Some("LUM")).validate().is_ok());
        assert!(list_value(ListKind::ProductCategory, None).validate().is_ok());
        assert!(list_value(ListKind::MaterialCategory, None).validate().is_ok());
        assert!(matches!(
            list_value(ListKind::FileType, Some("LUM")).validate(),
            Err(Error::InvalidValue(_))
        ));
    }

    #[test]
    fn values_are_coded_from_their_name_only_in_lists_giving_codes_and_without_one() {
        let taken = HashSet::from([Code::new("LUM").unwrap()]);

        let coded = |kind, code| list_value(kind, code).coded(&taken).unwrap().code;

        assert_eq!(coded(ListKind::Collection, None), Some(Code::new("LUM2").unwrap()));
        assert_eq!(
            coded(ListKind::Collection, Some("LMN")),
            Some(Code::new("LMN").unwrap())
        );
        assert_eq!(coded(ListKind::MaterialCategory, None), None);
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn list_values_are_read_by_their_ids_and_page_by_page_in_their_natural_order(pool: PgPool) {
        let ids: Vec<ListValueId> = sqlx::query_scalar(
            "INSERT INTO list_values (kind, name, code) VALUES ('material_category', 'Wood', NULL), \
             ('collection', 'Lumen', 'LUM'), ('material_category', 'Brass', NULL), ('file_type', 'Notice', NULL) \
             RETURNING id",
        )
        .fetch_all(&pool)
        .await
        .unwrap();

        let mut database = Database::from(pool);
        let page_size = NonZeroUsize::new(2).unwrap();
        let wanted = [ids[3], ids[0], ids[3], ListValueId(0)];

        let many = ReadOnlyRepository::<ListValue>::fetch_many(&mut database, &wanted)
            .await
            .unwrap();

        let first = ReadOnlyRepository::<ListValue>::fetch_page(
            &mut database,
            PageQuery::Page {
                limit: page_size,
                offset: 0,
            },
        )
        .await
        .unwrap();

        let last = ReadOnlyRepository::<ListValue>::fetch_page(
            &mut database,
            PageQuery::Page {
                limit: page_size,
                offset: 2,
            },
        )
        .await
        .unwrap();

        let expanded_many = ReadOnlyRepository::<Expanded<ListValue>>::fetch_many(&mut database, &wanted)
            .await
            .unwrap();

        let expanded_first = ReadOnlyRepository::<Expanded<ListValue>>::fetch_page(
            &mut database,
            PageQuery::Page {
                limit: page_size,
                offset: 0,
            },
        )
        .await
        .unwrap();

        let expanded_last = ReadOnlyRepository::<Expanded<ListValue>>::fetch_page(
            &mut database,
            PageQuery::Page {
                limit: page_size,
                offset: 2,
            },
        )
        .await
        .unwrap();

        let names = |records: Vec<&ListValue>| records.iter().map(|value| value.name.to_string()).collect::<Vec<_>>();

        assert_eq!(
            names(many.iter().map(|record| &record.data).collect()),
            ["Wood", "Notice"]
        );
        assert_eq!(
            names(first.records.iter().map(|record| &record.data).collect()),
            ["Lumen", "Brass"]
        );
        assert_eq!(
            names(last.records.iter().map(|record| &record.data).collect()),
            ["Wood", "Notice"]
        );
        assert_eq!((first.total, first.next, last.total, last.next), (4, Some(2), 4, None));
        assert_eq!(
            names(expanded_many.iter().map(|record| &record.entity).collect()),
            ["Wood", "Notice"]
        );
        assert_eq!(
            names(expanded_first.records.iter().map(|record| &record.entity).collect()),
            ["Lumen", "Brass"]
        );
        assert_eq!(
            names(expanded_last.records.iter().map(|record| &record.entity).collect()),
            ["Wood", "Notice"]
        );
        assert_eq!(
            (
                expanded_first.total,
                expanded_first.next,
                expanded_last.total,
                expanded_last.next
            ),
            (4, Some(2), 4, None)
        );
    }
}
