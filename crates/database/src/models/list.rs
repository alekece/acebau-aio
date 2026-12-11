//! The lists fields pick from, such as collections, each stored in its own table, and their values.

use std::{collections::HashSet, marker::PhantomData, num::NonZeroUsize};

use derive_where::derive_where;
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use sqlx::{
    AssertSqlSafe, Decode, Encode, FromRow, Postgres, Row, Type,
    encode::IsNull,
    error::BoxDynError,
    postgres::{PgArgumentBuffer, PgArguments, PgHasArrayType, PgRow, PgTypeInfo, PgValueRef},
    query::QueryAs,
};

use crate::{
    Entity, Error, Executor, Expandable, Expanded, Identity, ReadOnlyRepository, Record, Repository, SqlCompat,
    Validated, View,
    types::{Code, NonBlank},
};

/// Why a list value breaks one of its own rules.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ListValueError {
    /// Only collections and product categories code their values.
    #[error("the list gives its values no code")]
    UnexpectedCode,
}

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
    pub const fn has_codes(self) -> bool {
        matches!(self, Self::Collection | Self::ProductCategory)
    }
}

/// The OpenAPI descriptions of the types generic over a list, the same for every list.
#[cfg(feature = "utoipa")]
pub mod schema {
    use crate::types::NonBlank;

    /// The identifier of a list value within its list.
    #[derive(utoipa::ToSchema)]
    pub struct ListValueId(#[allow(dead_code)] i64);

    /// A value a field takes from its list: an existing one by its identifier, or one by its name, added to the list
    /// when it has none.
    #[derive(utoipa::ToSchema)]
    #[schema(rename_all = "snake_case")]
    #[allow(dead_code)]
    pub enum ListValueRef {
        /// The value of the list with this identifier.
        Id(ListValueId),
        /// The value of the list with this name.
        Name(NonBlank),
    }
}

mod sealed {
    /// A field of an item that takes its value from a list, such as a material's category.
    pub struct ListField {
        /// The kind of item, such as `material`.
        pub item: &'static str,
        /// The table of the items, each with an `id` and a `name`.
        pub table: &'static str,
        /// The column holding the value's identifier.
        pub column: &'static str,
    }

    /// Where a list is stored. Only this module's lists implement it, so the names below are the only ones the
    /// lists' queries are built from.
    pub trait Stored {
        /// The table holding the list's values.
        const TABLE: &'static str;
        /// The fields of items that take their value from the list.
        const FIELDS: &'static [ListField];
    }
}

use sealed::{ListField, Stored};

/// A list fields pick from, stored in its own table.
pub trait List: Stored + Send + Sync + Unpin + 'static {
    /// Which list it is.
    const KIND: ListKind;
}

/// The collections of products.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Collections;

/// The categories of products.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ProductCategories;

/// The categories of materials.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MaterialCategories;

/// The types of product files.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FileTypes;

impl Stored for Collections {
    const TABLE: &'static str = "collections";
    const FIELDS: &'static [ListField] = &[];
}

impl List for Collections {
    const KIND: ListKind = ListKind::Collection;
}

impl Stored for ProductCategories {
    const TABLE: &'static str = "product_categories";
    const FIELDS: &'static [ListField] = &[];
}

impl List for ProductCategories {
    const KIND: ListKind = ListKind::ProductCategory;
}

impl Stored for MaterialCategories {
    const TABLE: &'static str = "material_categories";
    const FIELDS: &'static [ListField] = &[ListField {
        item: "material",
        table: "materials",
        column: "category_id",
    }];
}

impl List for MaterialCategories {
    const KIND: ListKind = ListKind::MaterialCategory;
}

impl Stored for FileTypes {
    const TABLE: &'static str = "file_types";
    const FIELDS: &'static [ListField] = &[];
}

impl List for FileTypes {
    const KIND: ListKind = ListKind::FileType;
}

/// A list with how many values it holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct ListSummary {
    pub kind: ListKind,
    /// How many values it holds.
    pub size: u64,
}

impl FromRow<'_, PgRow> for ListSummary {
    fn from_row(row: &PgRow) -> Result<Self, sqlx::Error> {
        let size: i64 = row.try_get("size")?;

        let size = u64::try_from(size).map_err(|_| sqlx::Error::Decode("the list size is below 0".into()))?;

        Ok(Self {
            kind: row.try_get("kind")?,
            size,
        })
    }
}

/// The identifier of a value of the list `L`, which no other list's field takes.
#[derive_where(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(transparent, bound = ""))]
pub struct ListValueId<L>(i64, #[cfg_attr(feature = "serde", serde(skip))] PhantomData<fn() -> L>);

impl<L> ListValueId<L> {
    /// The identifier `id` of a value of the list `L`.
    pub const fn new(id: i64) -> Self {
        Self(id, PhantomData)
    }

    /// The number identifying the value within its list.
    pub const fn get(self) -> i64 {
        self.0
    }
}

impl<L> Type<Postgres> for ListValueId<L> {
    fn type_info() -> PgTypeInfo {
        <i64 as Type<Postgres>>::type_info()
    }
}

impl<L> PgHasArrayType for ListValueId<L> {
    fn array_type_info() -> PgTypeInfo {
        i64::array_type_info()
    }
}

impl<L> Encode<'_, Postgres> for ListValueId<L> {
    fn encode_by_ref(&self, buffer: &mut PgArgumentBuffer) -> Result<IsNull, BoxDynError> {
        <i64 as Encode<Postgres>>::encode_by_ref(&self.0, buffer)
    }
}

impl<'r, L> Decode<'r, Postgres> for ListValueId<L> {
    fn decode(value: PgValueRef<'r>) -> Result<Self, BoxDynError> {
        Ok(Self::new(<i64 as Decode<Postgres>>::decode(value)?))
    }
}

#[cfg(feature = "utoipa")]
impl<L> utoipa::PartialSchema for ListValueId<L> {
    fn schema() -> utoipa::openapi::RefOr<utoipa::openapi::schema::Schema> {
        <schema::ListValueId as utoipa::PartialSchema>::schema()
    }
}

#[cfg(feature = "utoipa")]
impl<L> utoipa::ToSchema for ListValueId<L> {
    fn name() -> std::borrow::Cow<'static, str> {
        <schema::ListValueId as utoipa::ToSchema>::name()
    }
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

/// A value a field takes from the list `L`: an existing one by its identifier, or one by its name, added to the list
/// when it has none.
#[derive_where(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Deserialize), serde(rename_all = "snake_case", bound = ""))]
pub enum ListValueRef<L> {
    /// The value of the list with this identifier.
    Id(ListValueId<L>),
    /// The value of the list with this name.
    Name(NonBlank),
}

#[cfg(feature = "utoipa")]
impl<L> utoipa::PartialSchema for ListValueRef<L> {
    fn schema() -> utoipa::openapi::RefOr<utoipa::openapi::schema::Schema> {
        <schema::ListValueRef as utoipa::PartialSchema>::schema()
    }
}

#[cfg(feature = "utoipa")]
impl<L> utoipa::ToSchema for ListValueRef<L> {
    fn name() -> std::borrow::Cow<'static, str> {
        <schema::ListValueRef as utoipa::ToSchema>::name()
    }

    fn schemas(schemas: &mut Vec<(String, utoipa::openapi::RefOr<utoipa::openapi::schema::Schema>)>) {
        <schema::ListValueRef as utoipa::ToSchema>::schemas(schemas);
    }
}

/// What a client sends to add a value to a list.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Deserialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct NewListValue {
    /// Unique within its list.
    pub name: NonBlank,
    /// Its code for SKUs, unique within its list, given only by collections and product categories, which make one
    /// from its name when left out.
    #[cfg_attr(feature = "serde", serde(default))]
    pub code: Option<Code>,
}

/// The fields of a list value that a client may change.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Deserialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct ListValuePatch {
    /// Unique within its list.
    #[cfg_attr(
        feature = "serde",
        serde(default, deserialize_with = "::serde_with::rust::unwrap_or_skip::deserialize")
    )]
    #[cfg_attr(feature = "utoipa", schema(nullable = false))]
    pub name: Option<NonBlank>,
    /// Its code for SKUs, unique within its list, in a list that gives codes.
    #[cfg_attr(
        feature = "serde",
        serde(default, deserialize_with = "::serde_with::rust::unwrap_or_skip::deserialize")
    )]
    #[cfg_attr(feature = "utoipa", schema(nullable = false))]
    pub code: Option<Code>,
}

/// A value of the list `L`, such as the collection Lumen. Items point to it, so renaming it renames it wherever it
/// is used.
#[derive_where(Debug, Clone, PartialEq, Eq)]
#[derive(FromRow)]
pub struct ListValue<L> {
    /// Unique within its list.
    pub name: NonBlank,
    /// Its code for SKUs, unique within its list, given only by collections and product categories.
    pub code: Option<Code>,
    #[sqlx(skip)]
    list: PhantomData<fn() -> L>,
}

impl<L: List> ListValue<L> {
    /// The value `name` of the list, with its `code`.
    pub fn new(name: NonBlank, code: Option<Code>) -> Self {
        Self {
            name,
            code,
            list: PhantomData,
        }
    }

    /// This value, coded from its name among the codes `taken` when its list gives codes and it has none. Fails with
    /// [`crate::types::CodeError::Unabbreviable`] when its name cannot make a code.
    pub fn coded(self, taken: &HashSet<Code>) -> Result<Self, Error> {
        if !L::KIND.has_codes() || self.code.is_some() {
            return Ok(self);
        }

        let code = Code::abbreviate(&self.name, taken)?;

        Ok(Self {
            code: Some(code),
            ..self
        })
    }

    /// The columns a value is read from: its identifier, its name and its code, none in a list without codes.
    fn columns() -> &'static str {
        if L::KIND.has_codes() {
            "id, name, code"
        } else {
            "id, name, NULL::text AS code"
        }
    }
}

impl<L: List> ListValueId<L> {
    /// The items using this value, by kind of item and name; none for an unknown value.
    pub async fn uses(self, database: &mut impl Executor) -> Result<Vec<ListValueUse>, Error> {
        if L::FIELDS.is_empty() {
            return Ok(Vec::new());
        }

        let items: Vec<String> = L::FIELDS
            .iter()
            .map(|field| {
                format!(
                    "SELECT '{}' AS item, id AS item_id, name FROM {} WHERE {} = $1",
                    field.item, field.table, field.column
                )
            })
            .collect();

        let uses = sqlx::query_as(AssertSqlSafe(format!(
            "{} ORDER BY item, name",
            items.join(" UNION ALL ")
        )))
        .bind(self)
        .fetch_all(database.executor())
        .await?;

        Ok(uses)
    }
}

impl<L: List> ListValueRef<L> {
    /// The identifier of the value this refers to, a value given by name being added to the list first, coded, when
    /// it has none. Fails as [`Repository::insert`] does.
    pub async fn id(&self, database: &mut impl Executor) -> Result<ListValueId<L>, Error> {
        let name = match self {
            Self::Id(id) => return Ok(*id),
            Self::Name(name) => name,
        };

        let mut transaction = database.begin().await?;

        let id = sqlx::query_scalar(AssertSqlSafe(format!("SELECT id FROM {} WHERE name = $1", L::TABLE)))
            .bind(name)
            .fetch_optional(transaction.executor())
            .await?;

        let id = match id {
            Some(id) => id,
            None => {
                let list_value = ListValue::<L>::new(name.clone(), None).validate()?;

                Repository::<ListValue<L>>::insert(&mut transaction, &list_value)
                    .await?
                    .id
            }
        };

        transaction.commit().await?;

        Ok(id)
    }
}

impl<L: List> Identity for ListValue<L> {
    type Id = ListValueId<L>;
}

impl<L: List> Expandable for ListValue<L> {
    type Metadata = ListValueMetadata;
}

impl<L: List> Entity for ListValue<L> {
    type New = Validated<Self>;
    type Patch = ListValuePatch;

    /// Rejects a code in a list that gives none.
    fn validate(self) -> Result<Validated<Self>, Error> {
        if self.code.is_some() && !L::KIND.has_codes() {
            return Err(ListValueError::UnexpectedCode.into());
        }

        Ok(Validated::new(self))
    }
}

impl<L: List> Expanded<ListValue<L>> {
    /// The query reading the values of the list by name, only those of `ids` when set, and at most `size` of them
    /// from the `offset`-th when set, with their uses.
    fn query<'q>(
        ids: Option<&'q [ListValueId<L>]>,
        offset: usize,
        size: Option<NonZeroUsize>,
    ) -> QueryAs<'q, Postgres, Record<Self>, PgArguments> {
        let counts: Vec<String> = L::FIELDS
            .iter()
            .map(|field| {
                format!(
                    "(SELECT count(*) FROM {table} WHERE {table}.{column} = {list}.id)",
                    table = field.table,
                    column = field.column,
                    list = L::TABLE
                )
            })
            .collect();

        let uses = if counts.is_empty() {
            "0::bigint".to_owned()
        } else {
            counts.join(" + ")
        };

        sqlx::query_as(AssertSqlSafe(format!(
            "SELECT {columns}, {uses} AS uses FROM {list} WHERE ($1::bigint[] IS NULL OR id = ANY($1)) \
             ORDER BY name LIMIT $2 OFFSET $3",
            columns = ListValue::<L>::columns(),
            list = L::TABLE
        )))
        .bind(ids)
        .bind(size.map(|size| size.get().to_sql()))
        .bind(offset.to_sql())
    }
}

impl<D: Executor, L: List> ReadOnlyRepository<ListValue<L>> for D {
    type Filter = ();

    async fn find(&mut self, _: ()) -> Result<Vec<Record<ListValue<L>>>, Error> {
        let records = sqlx::query_as(AssertSqlSafe(format!(
            "SELECT {} FROM {} ORDER BY name",
            ListValue::<L>::columns(),
            L::TABLE
        )))
        .fetch_all(self.executor())
        .await?;

        Ok(records)
    }

    async fn fetch_by_id(&mut self, id: ListValueId<L>) -> Result<Record<ListValue<L>>, Error> {
        sqlx::query_as(AssertSqlSafe(format!(
            "SELECT {} FROM {} WHERE id = $1",
            ListValue::<L>::columns(),
            L::TABLE
        )))
        .bind(id)
        .fetch_optional(self.executor())
        .await?
        .ok_or(Error::NotFound)
    }

    async fn fetch_many(&mut self, ids: &[ListValueId<L>]) -> Result<Vec<Record<ListValue<L>>>, Error> {
        let records = sqlx::query_as(AssertSqlSafe(format!(
            "SELECT {} FROM {} WHERE id = ANY($1) ORDER BY name",
            ListValue::<L>::columns(),
            L::TABLE
        )))
        .bind(ids)
        .fetch_all(self.executor())
        .await?;

        Ok(records)
    }

    async fn count(&mut self) -> Result<usize, Error> {
        let count = sqlx::query_scalar(AssertSqlSafe(format!("SELECT count(*) FROM {}", L::TABLE)))
            .fetch_one(self.executor())
            .await?;

        usize::from_sql(count)
    }

    async fn fetch_scan(&mut self, offset: usize, size: NonZeroUsize) -> Result<Vec<Record<ListValue<L>>>, Error> {
        let records = sqlx::query_as(AssertSqlSafe(format!(
            "SELECT {} FROM {} ORDER BY name LIMIT $1 OFFSET $2",
            ListValue::<L>::columns(),
            L::TABLE
        )))
        .bind(size.get().to_sql())
        .bind(offset.to_sql())
        .fetch_all(self.executor())
        .await?;

        Ok(records)
    }
}

impl<D: Executor, L: List> ReadOnlyRepository<Expanded<ListValue<L>>> for D {
    type Filter = ();

    async fn find(&mut self, _: ()) -> Result<Vec<Record<Expanded<ListValue<L>>>>, Error> {
        Ok(Expanded::<ListValue<L>>::query(None, 0, None)
            .fetch_all(self.executor())
            .await?)
    }

    async fn fetch_by_id(&mut self, id: ListValueId<L>) -> Result<Record<Expanded<ListValue<L>>>, Error> {
        Expanded::<ListValue<L>>::query(Some(&[id]), 0, None)
            .fetch_optional(self.executor())
            .await?
            .ok_or(Error::NotFound)
    }

    async fn fetch_many(&mut self, ids: &[ListValueId<L>]) -> Result<Vec<Record<Expanded<ListValue<L>>>>, Error> {
        Ok(Expanded::<ListValue<L>>::query(Some(ids), 0, None)
            .fetch_all(self.executor())
            .await?)
    }

    async fn count(&mut self) -> Result<usize, Error> {
        ReadOnlyRepository::<ListValue<L>>::count(self).await
    }

    async fn fetch_scan(
        &mut self,
        offset: usize,
        size: NonZeroUsize,
    ) -> Result<Vec<Record<Expanded<ListValue<L>>>>, Error> {
        Ok(Expanded::<ListValue<L>>::query(None, offset, Some(size))
            .fetch_all(self.executor())
            .await?)
    }
}

impl<D: Executor, L: List> Repository<ListValue<L>> for D {
    /// Stores a new value, coded from its name when its list gives codes and it has none. Fails with
    /// [`Error::UniqueViolation`] when another value of its list has its name or code.
    async fn insert(&mut self, new: &Validated<ListValue<L>>) -> Result<Record<ListValue<L>>, Error> {
        let list_value: &ListValue<L> = new;
        let mut transaction = self.begin().await?;

        if !L::KIND.has_codes() {
            let id = sqlx::query_scalar(AssertSqlSafe(format!(
                "INSERT INTO {} (name) VALUES ($1) RETURNING id",
                L::TABLE
            )))
            .bind(&list_value.name)
            .fetch_one(transaction.executor())
            .await?;

            transaction.commit().await?;

            return Ok(Record {
                id,
                data: list_value.clone(),
            });
        }

        let taken: HashSet<Code> = sqlx::query_scalar(AssertSqlSafe(format!("SELECT code FROM {}", L::TABLE)))
            .fetch_all(transaction.executor())
            .await?
            .into_iter()
            .collect();

        let list_value = list_value.clone().coded(&taken)?;

        let id = sqlx::query_scalar(AssertSqlSafe(format!(
            "INSERT INTO {} (name, code) VALUES ($1, $2) RETURNING id",
            L::TABLE
        )))
        .bind(&list_value.name)
        .bind(&list_value.code)
        .fetch_one(transaction.executor())
        .await?;

        transaction.commit().await?;

        Ok(Record { id, data: list_value })
    }

    async fn update(&mut self, id: ListValueId<L>, patch: ListValuePatch) -> Result<Record<ListValue<L>>, Error> {
        let mut transaction = self.begin().await?;

        let stored: Record<ListValue<L>> = sqlx::query_as(AssertSqlSafe(format!(
            "SELECT {} FROM {} WHERE id = $1 FOR UPDATE",
            ListValue::<L>::columns(),
            L::TABLE
        )))
        .bind(id)
        .fetch_optional(transaction.executor())
        .await?
        .ok_or(Error::NotFound)?;

        let validated =
            ListValue::<L>::new(patch.name.unwrap_or(stored.data.name), patch.code.or(stored.data.code)).validate()?;

        let list_value: &ListValue<L> = &validated;

        let query = if L::KIND.has_codes() {
            sqlx::query(AssertSqlSafe(format!(
                "UPDATE {} SET name = $2, code = $3 WHERE id = $1",
                L::TABLE
            )))
            .bind(id)
            .bind(&list_value.name)
            .bind(&list_value.code)
        } else {
            sqlx::query(AssertSqlSafe(format!(
                "UPDATE {} SET name = $2 WHERE id = $1",
                L::TABLE
            )))
            .bind(id)
            .bind(&list_value.name)
        };

        query.execute(transaction.executor()).await?;
        transaction.commit().await?;

        Ok(Record {
            id,
            data: validated.into_inner(),
        })
    }

    async fn delete(&mut self, id: ListValueId<L>) -> Result<(), Error> {
        let result = sqlx::query(AssertSqlSafe(format!("DELETE FROM {} WHERE id = $1", L::TABLE)))
            .bind(id)
            .execute(self.executor())
            .await?;

        if result.rows_affected() == 0 {
            return Err(Error::NotFound);
        }

        Ok(())
    }
}

impl<D: Executor> View<ListSummary> for D {
    type Filter = ();

    async fn find(&mut self, _: ()) -> Result<Vec<ListSummary>, Error> {
        let lists = sqlx::query_as("SELECT kind, size FROM lists ORDER BY kind")
            .fetch_all(self.executor())
            .await?;

        Ok(lists)
    }
}

#[cfg(test)]
mod tests {
    use sqlx::PgPool;

    use super::*;
    use crate::{Database, PageQuery};

    fn list_value<L: List>(code: Option<&str>) -> ListValue<L> {
        ListValue::new(
            NonBlank::new("Lumen").unwrap(),
            code.map(|code| Code::new(code).unwrap()),
        )
    }

    #[test]
    fn only_collections_and_product_categories_code_their_values() {
        assert!(list_value::<Collections>(Some("LUM")).validate().is_ok());
        assert!(list_value::<ProductCategories>(None).validate().is_ok());
        assert!(list_value::<MaterialCategories>(None).validate().is_ok());
        assert!(matches!(
            list_value::<FileTypes>(Some("LUM")).validate(),
            Err(Error::InvalidValue(_))
        ));
    }

    #[test]
    fn values_are_coded_from_their_name_only_in_lists_giving_codes_and_without_one() {
        let taken = HashSet::from([Code::new("LUM").unwrap()]);

        assert_eq!(
            list_value::<Collections>(None).coded(&taken).unwrap().code,
            Some(Code::new("LUM2").unwrap())
        );
        assert_eq!(
            list_value::<Collections>(Some("LMN")).coded(&taken).unwrap().code,
            Some(Code::new("LMN").unwrap())
        );
        assert_eq!(list_value::<MaterialCategories>(None).coded(&taken).unwrap().code, None);
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn list_values_are_read_by_their_ids_and_page_by_page_in_their_natural_order(pool: PgPool) {
        let ids: Vec<ListValueId<MaterialCategories>> = sqlx::query_scalar(
            "INSERT INTO material_categories (name) VALUES ('Wood'), ('Brass'), ('Textile'), ('Cable') RETURNING id",
        )
        .fetch_all(&pool)
        .await
        .unwrap();

        sqlx::query("INSERT INTO collections (name, code) VALUES ('Lumen', 'LUM')")
            .execute(&pool)
            .await
            .unwrap();

        let mut database = Database::from(pool);
        let page_size = NonZeroUsize::new(2).unwrap();
        let wanted = [ids[3], ids[0], ids[3], ListValueId::new(0)];

        let many = ReadOnlyRepository::<ListValue<MaterialCategories>>::fetch_many(&mut database, &wanted)
            .await
            .unwrap();

        let page = |offset| PageQuery::Page {
            limit: page_size,
            offset,
        };

        let first = ReadOnlyRepository::<ListValue<MaterialCategories>>::fetch_page(&mut database, page(0))
            .await
            .unwrap();

        let last = ReadOnlyRepository::<ListValue<MaterialCategories>>::fetch_page(&mut database, page(2))
            .await
            .unwrap();

        let expanded_many =
            ReadOnlyRepository::<Expanded<ListValue<MaterialCategories>>>::fetch_many(&mut database, &wanted)
                .await
                .unwrap();

        let expanded_first =
            ReadOnlyRepository::<Expanded<ListValue<MaterialCategories>>>::fetch_page(&mut database, page(0))
                .await
                .unwrap();

        let expanded_last =
            ReadOnlyRepository::<Expanded<ListValue<MaterialCategories>>>::fetch_page(&mut database, page(2))
                .await
                .unwrap();

        let names = |values: Vec<&ListValue<MaterialCategories>>| {
            values.iter().map(|value| value.name.to_string()).collect::<Vec<_>>()
        };

        assert_eq!(
            names(many.iter().map(|record| &record.data).collect()),
            ["Cable", "Wood"]
        );
        assert_eq!(
            names(first.records.iter().map(|record| &record.data).collect()),
            ["Brass", "Cable"]
        );
        assert_eq!(
            names(last.records.iter().map(|record| &record.data).collect()),
            ["Textile", "Wood"]
        );
        assert_eq!((first.total, first.next, last.total, last.next), (4, Some(2), 4, None));
        assert_eq!(
            names(expanded_many.iter().map(|record| &record.entity).collect()),
            ["Cable", "Wood"]
        );
        assert_eq!(
            names(expanded_first.records.iter().map(|record| &record.entity).collect()),
            ["Brass", "Cable"]
        );
        assert_eq!(
            names(expanded_last.records.iter().map(|record| &record.entity).collect()),
            ["Textile", "Wood"]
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

        let lists = View::<ListSummary>::find(&mut database, ()).await.unwrap();

        assert_eq!(
            lists,
            [
                ListSummary {
                    kind: ListKind::Collection,
                    size: 1
                },
                ListSummary {
                    kind: ListKind::ProductCategory,
                    size: 0
                },
                ListSummary {
                    kind: ListKind::MaterialCategory,
                    size: 4
                },
                ListSummary {
                    kind: ListKind::FileType,
                    size: 0
                },
            ]
        );
    }
}
