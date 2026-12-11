//! The vocabularies fields pick from, such as collections, each stored in its own table, and their terms.

use std::{collections::HashSet, marker::PhantomData, num::NonZeroUsize};

use derive_where::derive_where;
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use sqlx::{
    AssertSqlSafe, Decode, Encode, FromRow, Postgres, Type,
    encode::IsNull,
    error::BoxDynError,
    postgres::{PgArgumentBuffer, PgArguments, PgHasArrayType, PgRow, PgTypeInfo, PgValueRef},
    query::QueryAs,
};

use crate::{
    Connection, Entity, Error, Executor, Expandable, Expanded, Identity, ReadOnlyRepository, Record, Repository,
    SqlCompat, Validated, View,
    types::{Code, NonBlank},
};

/// Why a term breaks one of its own rules.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum TermError {
    /// Only collections and product categories code their terms.
    #[error("the vocabulary gives its terms no code")]
    UnexpectedCode,
}

/// A vocabulary fields pick from; there is no other.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, sqlx::Type)]
#[sqlx(type_name = "vocabulary_kind", rename_all = "snake_case")]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "snake_case"))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema), schema(rename_all = "snake_case"))]
pub enum VocabularyKind {
    /// The collections of products, each term with a code.
    Collection,
    /// The categories of products, each term with a code.
    ProductCategory,
    /// The categories of materials.
    MaterialCategory,
    /// The kinds of filament, such as PLA Matte.
    FilamentKind,
    /// The types of product files, such as a notice.
    FileType,
}

impl VocabularyKind {
    /// Whether the vocabulary gives each of its terms a code for SKUs.
    pub const fn has_codes(self) -> bool {
        matches!(self, Self::Collection | Self::ProductCategory)
    }

    /// The table holding the vocabulary's terms.
    const fn table(self) -> &'static str {
        match self {
            Self::Collection => "collections",
            Self::ProductCategory => "product_categories",
            Self::MaterialCategory => "material_categories",
            Self::FilamentKind => "filament_kinds",
            Self::FileType => "file_types",
        }
    }

    /// The full name of a product, such as « Lampe Ondra Mira ».
    const PRODUCT_NAME: &str = "concat_ws(' ', (SELECT name FROM product_categories WHERE id = products.category_id), (SELECT name FROM collections WHERE id = products.collection_id), products.name)";

    /// The fields of items that take their term from the vocabulary.
    const fn fields(self) -> &'static [VocabularyField] {
        match self {
            Self::MaterialCategory => &[VocabularyField {
                item: "material",
                table: "materials",
                column: "category_id",
                name: "name",
            }],
            Self::FilamentKind => &[VocabularyField {
                item: "filament",
                table: "filaments",
                column: "kind_id",
                name: "brand || ' ' || colour",
            }],
            Self::Collection => &[VocabularyField {
                item: "product",
                table: "products",
                column: "collection_id",
                name: Self::PRODUCT_NAME,
            }],
            Self::ProductCategory => &[VocabularyField {
                item: "product",
                table: "products",
                column: "category_id",
                name: Self::PRODUCT_NAME,
            }],
            Self::FileType => &[],
        }
    }
}

/// The OpenAPI description of a reference to a term, the same for every vocabulary.
#[cfg(feature = "utoipa")]
pub(crate) mod schema {
    use crate::{models::TermId, types::NonBlank};

    /// A term a field takes from its vocabulary: an existing one by its identifier, or one by its name, added to the
    /// vocabulary when it has none.
    #[derive(utoipa::ToSchema)]
    #[schema(rename_all = "snake_case")]
    #[allow(dead_code)]
    pub(crate) enum TermRef {
        /// The term of the vocabulary with this identifier.
        Id(TermId),
        /// The term of the vocabulary with this name.
        Name(NonBlank),
    }
}

/// A field of an item that takes its term from a vocabulary, such as a material's category.
struct VocabularyField {
    /// The kind of item, such as `material`.
    item: &'static str,
    /// The table of the items, each with an `id`.
    table: &'static str,
    /// The column holding the term's identifier.
    column: &'static str,
    /// The expression naming an item, such as `name`.
    name: &'static str,
}

/// A vocabulary fields pick from, stored in its own table.
pub trait Vocabulary: Send + Sync + Unpin + 'static {
    /// Which vocabulary it is.
    const KIND: VocabularyKind;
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

/// The kinds of filament.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FilamentKinds;

/// The types of product files.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FileTypes;

impl Vocabulary for Collections {
    const KIND: VocabularyKind = VocabularyKind::Collection;
}

impl Vocabulary for ProductCategories {
    const KIND: VocabularyKind = VocabularyKind::ProductCategory;
}

impl Vocabulary for MaterialCategories {
    const KIND: VocabularyKind = VocabularyKind::MaterialCategory;
}

impl Vocabulary for FilamentKinds {
    const KIND: VocabularyKind = VocabularyKind::FilamentKind;
}

impl Vocabulary for FileTypes {
    const KIND: VocabularyKind = VocabularyKind::FileType;
}

/// A vocabulary with how many terms it holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, FromRow)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct VocabularySummary {
    pub kind: VocabularyKind,
    /// How many terms it holds.
    #[sqlx(try_from = "i64")]
    pub size: u64,
}

/// Any of the vocabularies, for an identifier that names a term without saying of which vocabulary.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AnyVocabulary {}

/// The identifier of a term of the vocabulary `V`, which no other vocabulary's field takes; of a term of any vocabulary
/// when `V` is left out. No two terms share an identifier, whatever their vocabularies.
#[derive_where(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(transparent, bound = ""))]
pub struct TermId<V = AnyVocabulary>(i64, #[cfg_attr(feature = "serde", serde(skip))] PhantomData<fn() -> V>);

impl<V> TermId<V> {
    /// The identifier `id` of a term of the vocabulary `V`.
    pub const fn new(id: i64) -> Self {
        Self(id, PhantomData)
    }

    /// The number identifying the term.
    pub const fn get(self) -> i64 {
        self.0
    }
}

#[cfg(feature = "utoipa")]
impl<V> utoipa::PartialSchema for TermId<V> {
    fn schema() -> utoipa::openapi::RefOr<utoipa::openapi::schema::Schema> {
        use utoipa::openapi::schema::{KnownFormat, ObjectBuilder, SchemaFormat, Type};

        ObjectBuilder::new()
            .schema_type(Type::Integer)
            .format(Some(SchemaFormat::KnownFormat(KnownFormat::Int64)))
            .description(Some(
                "The identifier of a term, which no value of another vocabulary shares.",
            ))
            .into()
    }
}

#[cfg(feature = "utoipa")]
impl<V> utoipa::ToSchema for TermId<V> {
    fn name() -> std::borrow::Cow<'static, str> {
        "TermId".into()
    }
}

impl<V> Type<Postgres> for TermId<V> {
    fn type_info() -> PgTypeInfo {
        <i64 as Type<Postgres>>::type_info()
    }
}

impl<V> PgHasArrayType for TermId<V> {
    fn array_type_info() -> PgTypeInfo {
        i64::array_type_info()
    }
}

impl<V> Encode<'_, Postgres> for TermId<V> {
    fn encode_by_ref(&self, buffer: &mut PgArgumentBuffer) -> Result<IsNull, BoxDynError> {
        <i64 as Encode<Postgres>>::encode_by_ref(&self.0, buffer)
    }
}

impl<'r, V> Decode<'r, Postgres> for TermId<V> {
    fn decode(value: PgValueRef<'r>) -> Result<Self, BoxDynError> {
        Ok(Self::new(<i64 as Decode<Postgres>>::decode(value)?))
    }
}

/// How many items use a term.
#[derive(Debug, Clone, Copy, PartialEq, Eq, FromRow)]
pub struct TermMetadata {
    #[sqlx(try_from = "i64")]
    pub uses: u64,
}

/// An item using a term, such as a material of a material category.
#[derive(Debug, Clone, PartialEq, Eq, FromRow)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct TermUse {
    /// The kind of item, such as `material`.
    pub item: String,
    /// The item's identifier among the items of its kind.
    pub item_id: i64,
    /// The item's name.
    pub name: String,
}

/// A term a field takes from the vocabulary `V`: an existing one by its identifier, or one by its name, added to the
/// vocabulary when it has none.
#[derive_where(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Deserialize), serde(rename_all = "snake_case", bound = ""))]
pub enum TermRef<V> {
    /// The term of the vocabulary with this identifier.
    Id(TermId<V>),
    /// The term of the vocabulary with this name.
    Name(NonBlank),
}

/// What a client sends to add a term to a vocabulary.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Deserialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct NewTerm {
    /// Unique within its vocabulary.
    pub name: NonBlank,
    /// Its code for SKUs, unique within its vocabulary, given only by collections and product categories, which make
    /// one from its name when left out.
    #[cfg_attr(feature = "serde", serde(default))]
    pub code: Option<Code>,
}

/// The fields of a term that a client may change.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Deserialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct TermPatch {
    /// Unique within its vocabulary.
    #[cfg_attr(
        feature = "serde",
        serde(default, deserialize_with = "::serde_with::rust::unwrap_or_skip::deserialize")
    )]
    #[cfg_attr(feature = "utoipa", schema(nullable = false))]
    pub name: Option<NonBlank>,
    /// Its code for SKUs, unique within its vocabulary, in a vocabulary that gives codes.
    #[cfg_attr(
        feature = "serde",
        serde(default, deserialize_with = "::serde_with::rust::unwrap_or_skip::deserialize")
    )]
    #[cfg_attr(feature = "utoipa", schema(nullable = false))]
    pub code: Option<Code>,
}

/// A term of the vocabulary `V`, such as the collection Lumen. Items point to it, so renaming it renames it wherever it
/// is used.
#[derive_where(Debug, Clone, PartialEq, Eq)]
#[derive(FromRow)]
pub struct Term<V> {
    /// Unique within its vocabulary.
    pub name: NonBlank,
    /// Its code for SKUs, unique within its vocabulary, given only by collections and product categories.
    pub code: Option<Code>,
    #[sqlx(skip)]
    vocabulary: PhantomData<fn() -> V>,
}

impl<V: Vocabulary> Term<V> {
    /// The term `name` of the vocabulary, with its `code`.
    pub fn new(name: NonBlank, code: Option<Code>) -> Self {
        Self {
            name,
            code,
            vocabulary: PhantomData,
        }
    }

    /// This term, coded from its name among the codes `taken` when its vocabulary gives codes and it has none. Fails
    /// with [`crate::types::CodeError::Unabbreviable`] when its name cannot make a code.
    pub fn coded(self, taken: &HashSet<Code>) -> Result<Self, Error> {
        if !V::KIND.has_codes() || self.code.is_some() {
            return Ok(self);
        }

        let code = Code::abbreviate(&self.name, taken)?;

        Ok(Self {
            code: Some(code),
            ..self
        })
    }

    /// The query reading the terms of the vocabulary as `O`, only those of `ids` when set, and at most `size` of them
    /// from the `offset`-th when set, each with its identifier, its name, its code, none in a vocabulary without codes,
    /// and how many items use it.
    fn query<'q, O>(
        ids: Option<&'q [TermId<V>]>,
        offset: usize,
        size: Option<NonZeroUsize>,
    ) -> QueryAs<'q, Postgres, O, PgArguments>
    where
        O: for<'r> FromRow<'r, PgRow>,
    {
        let table = V::KIND.table();
        let code = if V::KIND.has_codes() {
            "code"
        } else {
            "NULL::text AS code"
        };

        let counts: Vec<String> = V::KIND
            .fields()
            .iter()
            .map(|field| {
                format!(
                    "(SELECT count(*) FROM {items} WHERE {items}.{column} = {table}.id)",
                    items = field.table,
                    column = field.column,
                )
            })
            .collect();

        let uses = if counts.is_empty() {
            "0::bigint".to_owned()
        } else {
            counts.join(" + ")
        };

        sqlx::query_as(AssertSqlSafe(format!(
            "SELECT id, name, {code}, {uses} AS uses FROM {table} WHERE ($1::bigint[] IS NULL OR id = ANY($1)) \
             ORDER BY name LIMIT $2 OFFSET $3"
        )))
        .bind(ids)
        .bind(size.map(|size| size.get().to_sql()))
        .bind(offset.to_sql())
    }
}

impl<V: Vocabulary> TermId<V> {
    /// The items using this term; none for an unknown term.
    pub async fn uses(self, database: &mut impl Connection) -> Result<Vec<TermUse>, Error> {
        if V::KIND.fields().is_empty() {
            return Ok(Vec::new());
        }

        let items: Vec<String> = V::KIND
            .fields()
            .iter()
            .map(|field| {
                format!(
                    "SELECT '{}' AS item, id AS item_id, {} AS name FROM {} WHERE {} = $1",
                    field.item, field.name, field.table, field.column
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

impl<V: Vocabulary> TermRef<V> {
    /// The identifier of the term this refers to, a term given by name being added to the vocabulary first, coded, when
    /// it has none. Fails as [`Repository::insert`] does.
    pub async fn id(&self, database: &mut impl Connection) -> Result<TermId<V>, Error> {
        let name = match self {
            Self::Id(id) => return Ok(*id),
            Self::Name(name) => name,
        };

        let mut transaction = database.begin().await?;

        let id = sqlx::query_scalar(AssertSqlSafe(format!(
            "SELECT id FROM {} WHERE name = $1",
            V::KIND.table()
        )))
        .bind(name)
        .fetch_optional(transaction.executor())
        .await?;

        let id = match id {
            Some(id) => id,
            None => {
                let term = Term::<V>::new(name.clone(), None).validate()?;

                Repository::<Term<V>>::insert(&mut transaction, &term).await?.id
            }
        };

        transaction.commit().await?;

        Ok(id)
    }
}

impl<V: Vocabulary> Identity for Term<V> {
    type Id = TermId<V>;
}

impl<V: Vocabulary> Expandable for Term<V> {
    type Metadata = TermMetadata;
}

impl<V: Vocabulary> Entity for Term<V> {
    type New = Validated<Self>;
    type Patch = TermPatch;

    /// Rejects a code in a vocabulary that gives none.
    fn validate(self) -> Result<Validated<Self>, Error> {
        if self.code.is_some() && !V::KIND.has_codes() {
            return Err(TermError::UnexpectedCode.into());
        }

        Ok(Validated::new(self))
    }
}

impl<C: Connection, V: Vocabulary> ReadOnlyRepository<Term<V>> for C {
    type Filter = ();

    async fn find(&mut self, _: ()) -> Result<Vec<Record<Term<V>>>, Error> {
        Ok(Term::<V>::query(None, 0, None).fetch_all(self.executor()).await?)
    }

    async fn fetch_by_id(&mut self, id: TermId<V>) -> Result<Record<Term<V>>, Error> {
        Term::<V>::query(Some(&[id]), 0, None)
            .fetch_optional(self.executor())
            .await?
            .ok_or(Error::NotFound)
    }

    async fn fetch_many(&mut self, ids: &[TermId<V>]) -> Result<Vec<Record<Term<V>>>, Error> {
        Ok(Term::<V>::query(Some(ids), 0, None).fetch_all(self.executor()).await?)
    }

    async fn count(&mut self) -> Result<usize, Error> {
        let count = sqlx::query_scalar(AssertSqlSafe(format!("SELECT count(*) FROM {}", V::KIND.table())))
            .fetch_one(self.executor())
            .await?;

        usize::from_sql(count)
    }

    async fn fetch_scan(&mut self, offset: usize, size: NonZeroUsize) -> Result<Vec<Record<Term<V>>>, Error> {
        Ok(Term::<V>::query(None, offset, Some(size))
            .fetch_all(self.executor())
            .await?)
    }
}

impl<C: Connection, V: Vocabulary> ReadOnlyRepository<Expanded<Term<V>>> for C {
    type Filter = ();

    async fn find(&mut self, _: ()) -> Result<Vec<Record<Expanded<Term<V>>>>, Error> {
        Ok(Term::<V>::query(None, 0, None).fetch_all(self.executor()).await?)
    }

    async fn fetch_by_id(&mut self, id: TermId<V>) -> Result<Record<Expanded<Term<V>>>, Error> {
        Term::<V>::query(Some(&[id]), 0, None)
            .fetch_optional(self.executor())
            .await?
            .ok_or(Error::NotFound)
    }

    async fn fetch_many(&mut self, ids: &[TermId<V>]) -> Result<Vec<Record<Expanded<Term<V>>>>, Error> {
        Ok(Term::<V>::query(Some(ids), 0, None).fetch_all(self.executor()).await?)
    }

    async fn count(&mut self) -> Result<usize, Error> {
        ReadOnlyRepository::<Term<V>>::count(self).await
    }

    async fn fetch_scan(&mut self, offset: usize, size: NonZeroUsize) -> Result<Vec<Record<Expanded<Term<V>>>>, Error> {
        Ok(Term::<V>::query(None, offset, Some(size))
            .fetch_all(self.executor())
            .await?)
    }
}

impl<C: Connection, V: Vocabulary> Repository<Term<V>> for C {
    /// Stores a new term, coded from its name when its vocabulary gives codes and it has none. Fails with
    /// [`Error::UniqueViolation`] when another term of its vocabulary has its name or code.
    async fn insert(&mut self, new: &Validated<Term<V>>) -> Result<Record<Term<V>>, Error> {
        let table = V::KIND.table();
        let mut transaction = self.begin().await?;

        let taken: HashSet<Code> = if V::KIND.has_codes() && new.code.is_none() {
            sqlx::query_scalar(AssertSqlSafe(format!("SELECT code FROM {table}")))
                .fetch_all(transaction.executor())
                .await?
                .into_iter()
                .collect()
        } else {
            HashSet::new()
        };

        let term = Term::<V>::clone(new).coded(&taken)?;

        let query = if V::KIND.has_codes() {
            sqlx::query_scalar(AssertSqlSafe(format!(
                "INSERT INTO {table} (name, code) VALUES ($1, $2) RETURNING id"
            )))
            .bind(&term.name)
            .bind(&term.code)
        } else {
            sqlx::query_scalar(AssertSqlSafe(format!(
                "INSERT INTO {table} (name) VALUES ($1) RETURNING id"
            )))
            .bind(&term.name)
        };

        let id = query.fetch_one(transaction.executor()).await?;

        transaction.commit().await?;

        Ok(Record { id, data: term })
    }

    async fn update(&mut self, id: TermId<V>, patch: TermPatch) -> Result<Record<Term<V>>, Error> {
        let table = V::KIND.table();
        let mut transaction = self.begin().await?;

        let stored: Record<Term<V>> = if V::KIND.has_codes() {
            sqlx::query_as(AssertSqlSafe(format!(
                "SELECT id, name, code FROM {table} WHERE id = $1 FOR UPDATE"
            )))
        } else {
            sqlx::query_as(AssertSqlSafe(format!(
                "SELECT id, name, NULL::text AS code FROM {table} WHERE id = $1 FOR UPDATE"
            )))
        }
        .bind(id)
        .fetch_optional(transaction.executor())
        .await?
        .ok_or(Error::NotFound)?;

        let term =
            Term::<V>::new(patch.name.unwrap_or(stored.data.name), patch.code.or(stored.data.code)).validate()?;

        let query = if V::KIND.has_codes() {
            sqlx::query(AssertSqlSafe(format!(
                "UPDATE {table} SET name = $2, code = $3 WHERE id = $1"
            )))
            .bind(id)
            .bind(&term.name)
            .bind(&term.code)
        } else {
            sqlx::query(AssertSqlSafe(format!("UPDATE {table} SET name = $2 WHERE id = $1")))
                .bind(id)
                .bind(&term.name)
        };

        query.execute(transaction.executor()).await?;
        transaction.commit().await?;

        Ok(Record {
            id,
            data: term.into_inner(),
        })
    }

    async fn delete(&mut self, id: TermId<V>) -> Result<(), Error> {
        let result = sqlx::query(AssertSqlSafe(format!("DELETE FROM {} WHERE id = $1", V::KIND.table())))
            .bind(id)
            .execute(self.executor())
            .await?;

        if result.rows_affected() == 0 {
            return Err(Error::NotFound);
        }

        Ok(())
    }
}

impl<C: Connection> View<VocabularySummary> for C {
    type Filter = ();

    async fn find(&mut self, _: ()) -> Result<Vec<VocabularySummary>, Error> {
        let vocabularies = sqlx::query_as("SELECT kind, size FROM vocabularies ORDER BY kind")
            .fetch_all(self.executor())
            .await?;

        Ok(vocabularies)
    }
}

#[cfg(test)]
mod tests {
    use sqlx::PgPool;

    use super::*;
    use crate::{Database, PageQuery};

    fn term<V: Vocabulary>(code: Option<&str>) -> Term<V> {
        Term::new(
            NonBlank::new("Lumen").unwrap(),
            code.map(|code| Code::new(code).unwrap()),
        )
    }

    #[test]
    fn only_collections_and_product_categories_code_their_values() {
        assert!(term::<Collections>(Some("LUM")).validate().is_ok());
        assert!(term::<ProductCategories>(None).validate().is_ok());
        assert!(term::<MaterialCategories>(None).validate().is_ok());
        assert!(matches!(
            term::<FileTypes>(Some("LUM")).validate(),
            Err(Error::InvalidValue(_))
        ));
    }

    #[test]
    fn terms_are_coded_from_their_name_only_in_vocabularies_giving_codes_and_without_one() {
        let taken = HashSet::from([Code::new("LUM").unwrap()]);

        assert_eq!(
            term::<Collections>(None).coded(&taken).unwrap().code,
            Some(Code::new("LUM2").unwrap())
        );
        assert_eq!(
            term::<Collections>(Some("LMN")).coded(&taken).unwrap().code,
            Some(Code::new("LMN").unwrap())
        );
        assert_eq!(term::<MaterialCategories>(None).coded(&taken).unwrap().code, None);
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn terms_are_read_by_their_ids_and_page_by_page_in_their_natural_order(pool: PgPool) {
        let ids: Vec<TermId<MaterialCategories>> = sqlx::query_scalar(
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
        let wanted = [ids[3], ids[0], ids[3], TermId::new(0)];

        let many = ReadOnlyRepository::<Term<MaterialCategories>>::fetch_many(&mut database, &wanted)
            .await
            .unwrap();

        let page = |offset| PageQuery::Page {
            limit: page_size,
            offset,
        };

        let first = ReadOnlyRepository::<Term<MaterialCategories>>::fetch_page(&mut database, page(0))
            .await
            .unwrap();

        let last = ReadOnlyRepository::<Term<MaterialCategories>>::fetch_page(&mut database, page(2))
            .await
            .unwrap();

        let expanded_many =
            ReadOnlyRepository::<Expanded<Term<MaterialCategories>>>::fetch_many(&mut database, &wanted)
                .await
                .unwrap();

        let expanded_first =
            ReadOnlyRepository::<Expanded<Term<MaterialCategories>>>::fetch_page(&mut database, page(0))
                .await
                .unwrap();

        let expanded_last =
            ReadOnlyRepository::<Expanded<Term<MaterialCategories>>>::fetch_page(&mut database, page(2))
                .await
                .unwrap();

        let names = |values: Vec<&Term<MaterialCategories>>| {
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

        let vocabularies = View::<VocabularySummary>::fetch_all(&mut database).await.unwrap();

        assert_eq!(
            vocabularies,
            [
                VocabularySummary {
                    kind: VocabularyKind::Collection,
                    size: 1
                },
                VocabularySummary {
                    kind: VocabularyKind::ProductCategory,
                    size: 0
                },
                VocabularySummary {
                    kind: VocabularyKind::MaterialCategory,
                    size: 4
                },
                VocabularySummary {
                    kind: VocabularyKind::FilamentKind,
                    size: 9
                },
                VocabularySummary {
                    kind: VocabularyKind::FileType,
                    size: 0
                },
            ]
        );
    }
}
