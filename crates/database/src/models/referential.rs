//! The referentials fields pick from, built in such as the collections or created by the user such as Couleur, and
//! their entries.

use std::{collections::HashSet, marker::PhantomData, num::NonZeroUsize};

use derive_where::derive_where;
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use sqlx::{
    Decode, Encode, FromRow, Postgres, Row, Type,
    encode::IsNull,
    error::BoxDynError,
    postgres::{PgArgumentBuffer, PgArguments, PgHasArrayType, PgRow, PgTypeInfo, PgValueRef},
    query::QueryAs,
};

use crate::{
    Connection, Entity, Error, Executor, Expandable, Expanded, Identity, ReadOnlyRepository, Record, Repository,
    SqlCompat, Validated,
    types::{Code, CodeError, NonBlank, Shade},
};

/// Why a referential breaks one of its rules, or cannot be changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ReferentialError {
    /// A built-in referential is neither created, renamed nor deleted.
    #[error("the referential is built in")]
    Builtin,
    /// A referential the user creates gives its entries codes.
    #[error("a referential the user creates cannot be plain")]
    Plain,
}

/// Why an entry breaks a rule of its referential's shape.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum EntryError {
    /// Only the entries of a code or colour referential have a code.
    #[error("the referential gives its entries no code")]
    UnexpectedCode,
    /// The entries of a code or colour referential each have a code.
    #[error("the referential gives each of its entries a code")]
    MissingCode,
    /// Only the entries of a colour referential have a shade.
    #[error("the referential gives its entries no shade")]
    UnexpectedShade,
}

/// What the entries of a referential hold beside their name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, sqlx::Type)]
#[sqlx(type_name = "referential_shape", rename_all = "snake_case")]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "snake_case"))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema), schema(rename_all = "snake_case"))]
pub enum ReferentialShape {
    /// Nothing else.
    Plain,
    /// A code for SKUs.
    Code,
    /// A code for SKUs and, optionally, the shade of the colour.
    Colour,
}

/// A referential the application defines; there is no other.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, sqlx::Type)]
#[sqlx(type_name = "builtin_referential", rename_all = "snake_case")]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "snake_case"))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema), schema(rename_all = "snake_case"))]
pub enum BuiltinReferential {
    /// The collections of products, each entry with a code.
    Collection,
    /// The categories of products, each entry with a code.
    ProductCategory,
    /// The categories of materials.
    MaterialCategory,
    /// The kinds of filament, such as PLA Matte.
    FilamentKind,
    /// The types of product files, such as a notice.
    FileType,
}

/// The identifier of a referential.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, sqlx::Type)]
#[sqlx(transparent)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(transparent))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct ReferentialId(pub i64);

/// Which referential it is: a built-in one, or one the user created.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize), serde(rename_all = "snake_case"))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema), schema(rename_all = "snake_case"))]
pub enum ReferentialKind {
    /// A referential the application defines, which the interface names in each language.
    Builtin(BuiltinReferential),
    /// A referential the user created, such as Couleur, under its name, unique among referentials.
    #[cfg_attr(feature = "serde", serde(rename = "name"))]
    #[cfg_attr(feature = "utoipa", schema(rename = "name"))]
    User(NonBlank),
}

/// A list fields pick from, whose entries hold what its shape says. Renaming it renames it wherever it is used.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct Referential {
    #[cfg_attr(feature = "serde", serde(flatten))]
    pub kind: ReferentialKind,
    /// Set when the referential is created, and kept.
    pub shape: ReferentialShape,
}

/// The fields of a referential the user created that a client may change.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Deserialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct ReferentialPatch {
    /// Unique among referentials.
    #[cfg_attr(
        feature = "serde",
        serde(default, deserialize_with = "::serde_with::rust::unwrap_or_skip::deserialize")
    )]
    #[cfg_attr(feature = "utoipa", schema(nullable = false))]
    pub name: Option<NonBlank>,
}

/// How many entries a referential holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, FromRow)]
pub struct ReferentialMetadata {
    #[sqlx(try_from = "i64")]
    pub size: u64,
}

/// A built-in referential whose entries a field takes, such as the material categories.
pub trait Builtin: Send + Sync + Unpin + 'static {
    /// Which referential it is.
    const REFERENTIAL: BuiltinReferential;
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

impl Builtin for Collections {
    const REFERENTIAL: BuiltinReferential = BuiltinReferential::Collection;
}

impl Builtin for ProductCategories {
    const REFERENTIAL: BuiltinReferential = BuiltinReferential::ProductCategory;
}

impl Builtin for MaterialCategories {
    const REFERENTIAL: BuiltinReferential = BuiltinReferential::MaterialCategory;
}

impl Builtin for FilamentKinds {
    const REFERENTIAL: BuiltinReferential = BuiltinReferential::FilamentKind;
}

impl Builtin for FileTypes {
    const REFERENTIAL: BuiltinReferential = BuiltinReferential::FileType;
}

/// Any of the referentials, for an identifier that names an entry without saying of which referential.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AnyReferential {}

/// The identifier of an entry of the built-in referential `R`, which no field of another referential takes; of an
/// entry of any referential when `R` is left out. No two entries share an identifier, whatever their referentials.
#[derive_where(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(transparent, bound = ""))]
pub struct EntryId<R = AnyReferential>(i64, #[cfg_attr(feature = "serde", serde(skip))] PhantomData<fn() -> R>);

impl<R> EntryId<R> {
    /// The identifier `id` of an entry of the referential `R`.
    pub const fn new(id: i64) -> Self {
        Self(id, PhantomData)
    }

    /// The number identifying the entry.
    pub const fn get(self) -> i64 {
        self.0
    }
}

#[cfg(feature = "utoipa")]
impl<R> utoipa::PartialSchema for EntryId<R> {
    fn schema() -> utoipa::openapi::RefOr<utoipa::openapi::schema::Schema> {
        use utoipa::openapi::schema::{KnownFormat, ObjectBuilder, SchemaFormat, Type};

        ObjectBuilder::new()
            .schema_type(Type::Integer)
            .format(Some(SchemaFormat::KnownFormat(KnownFormat::Int64)))
            .description(Some(
                "The identifier of an entry, which no entry of another referential shares.",
            ))
            .into()
    }
}

#[cfg(feature = "utoipa")]
impl<R> utoipa::ToSchema for EntryId<R> {
    fn name() -> std::borrow::Cow<'static, str> {
        "EntryId".into()
    }
}

impl<R> Type<Postgres> for EntryId<R> {
    fn type_info() -> PgTypeInfo {
        <i64 as Type<Postgres>>::type_info()
    }
}

impl<R> PgHasArrayType for EntryId<R> {
    fn array_type_info() -> PgTypeInfo {
        i64::array_type_info()
    }
}

impl<R> Encode<'_, Postgres> for EntryId<R> {
    fn encode_by_ref(&self, buffer: &mut PgArgumentBuffer) -> Result<IsNull, BoxDynError> {
        <i64 as Encode<Postgres>>::encode_by_ref(&self.0, buffer)
    }
}

impl<'r, R> Decode<'r, Postgres> for EntryId<R> {
    fn decode(value: PgValueRef<'r>) -> Result<Self, BoxDynError> {
        Ok(Self::new(<i64 as Decode<Postgres>>::decode(value)?))
    }
}

/// The OpenAPI description of a reference to an entry, the same for every built-in referential.
#[cfg(feature = "utoipa")]
pub(crate) mod schema {
    use crate::{models::EntryId, types::NonBlank};

    /// An entry a field takes from its referential: an existing one by its identifier, or one by its name, added to
    /// the referential when it has none.
    #[derive(utoipa::ToSchema)]
    #[schema(rename_all = "snake_case")]
    #[allow(dead_code)]
    pub(crate) enum EntryRef {
        /// The entry of the referential with this identifier.
        Id(EntryId),
        /// The entry of the referential with this name.
        Name(NonBlank),
    }
}

/// An entry a field takes from the built-in referential `R`: an existing one by its identifier, or one by its name,
/// added to the referential when it has none.
#[derive_where(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Deserialize), serde(rename_all = "snake_case", bound = ""))]
pub enum EntryRef<R> {
    /// The entry of the referential with this identifier.
    Id(EntryId<R>),
    /// The entry of the referential with this name.
    Name(NonBlank),
}

/// What an entry holds beside its name, as its referential's shape requires.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EntryShape {
    /// Nothing else, in a plain referential.
    Plain,
    /// Its code for SKUs, unique within its referential.
    Code(Code),
    /// Its code for SKUs, unique within its referential, and the shade of the colour when known.
    Colour { code: Code, shade: Option<Shade> },
}

impl EntryShape {
    /// What an entry of a referential of shape `shape` holds with `code` and `shade`. Fails with
    /// [`EntryError::UnexpectedCode`] for a code in a plain referential, [`EntryError::MissingCode`] without a code
    /// in another one, and [`EntryError::UnexpectedShade`] for a shade outside a colour referential.
    pub fn new(shape: ReferentialShape, code: Option<Code>, shade: Option<Shade>) -> Result<Self, EntryError> {
        match (shape, code, shade) {
            (ReferentialShape::Plain, Some(_), _) => Err(EntryError::UnexpectedCode),
            (ReferentialShape::Code | ReferentialShape::Colour, None, _) => Err(EntryError::MissingCode),
            (ReferentialShape::Plain | ReferentialShape::Code, _, Some(_)) => Err(EntryError::UnexpectedShade),
            (ReferentialShape::Plain, None, None) => Ok(Self::Plain),
            (ReferentialShape::Code, Some(code), None) => Ok(Self::Code(code)),
            (ReferentialShape::Colour, Some(code), shade) => Ok(Self::Colour { code, shade }),
        }
    }

    /// The shape of the referentials whose entries hold this.
    pub const fn shape(&self) -> ReferentialShape {
        match self {
            Self::Plain => ReferentialShape::Plain,
            Self::Code(_) => ReferentialShape::Code,
            Self::Colour { .. } => ReferentialShape::Colour,
        }
    }

    pub fn code(&self) -> Option<&Code> {
        match self {
            Self::Plain => None,
            Self::Code(code) | Self::Colour { code, .. } => Some(code),
        }
    }

    pub fn shade(&self) -> Option<&Shade> {
        match self {
            Self::Colour { shade, .. } => shade.as_ref(),
            Self::Plain | Self::Code(_) => None,
        }
    }
}

/// An entry of a referential, such as the collection Lumen or Café of Couleur. Items point to it, so renaming it
/// renames it wherever it is used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// The referential it belongs to.
    pub referential_id: ReferentialId,
    /// Unique within its referential.
    pub name: NonBlank,
    pub shape: EntryShape,
}

/// What creates an entry of a referential: one without a code in a code or colour referential gets one made from its
/// name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewEntry {
    /// The referential it belongs to.
    pub referential_id: ReferentialId,
    /// Unique within its referential.
    pub name: NonBlank,
    /// Its code for SKUs, unique within its referential, only in a code or colour referential.
    pub code: Option<Code>,
    /// The shade of its colour, only in a colour referential.
    pub shade: Option<Shade>,
}

/// The fields of an entry that a client may change.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Deserialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct EntryPatch {
    /// Unique within its referential.
    #[cfg_attr(
        feature = "serde",
        serde(default, deserialize_with = "::serde_with::rust::unwrap_or_skip::deserialize")
    )]
    #[cfg_attr(feature = "utoipa", schema(nullable = false))]
    pub name: Option<NonBlank>,
    /// Its code for SKUs, unique within its referential, only in a code or colour referential.
    #[cfg_attr(
        feature = "serde",
        serde(default, deserialize_with = "::serde_with::rust::unwrap_or_skip::deserialize")
    )]
    #[cfg_attr(feature = "utoipa", schema(nullable = false))]
    pub code: Option<Code>,
    /// The shade of its colour, only in a colour referential; `null` clears it.
    #[cfg_attr(feature = "serde", serde(default, with = "::serde_with::rust::double_option"))]
    #[cfg_attr(feature = "utoipa", schema(value_type = Option<Shade>, nullable = true))]
    pub shade: Option<Option<Shade>>,
}

/// Which entries to find: every one, or only those of a referential.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct EntryFilter {
    pub referential_id: Option<ReferentialId>,
}

/// How many items use an entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, FromRow)]
pub struct EntryMetadata {
    #[sqlx(try_from = "i64")]
    pub uses: u64,
}

/// An item using an entry, such as a material of a material category.
#[derive(Debug, Clone, PartialEq, Eq, FromRow)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct EntryUse {
    /// The kind of item, such as `material`.
    pub item: String,
    /// The item's identifier among the items of its kind.
    pub item_id: i64,
    /// The item's name.
    pub name: String,
}

impl Referential {
    /// The code of a new entry of this referential named `name` among entries coded `taken`: as
    /// [`Code::abbreviate`] makes it in a built-in referential, and as [`Code::abbreviate_words`] does in one the user
    /// created.
    fn abbreviate(&self, name: &NonBlank, taken: &HashSet<Code>) -> Result<Code, CodeError> {
        match self.kind {
            ReferentialKind::Builtin(_) => Code::abbreviate(name, taken),
            ReferentialKind::User(_) => Code::abbreviate_words(name, taken),
        }
    }

    /// The query reading the referentials as `O`, only those of `ids` when set, and at most `size` of them from the
    /// `offset`-th when set, the built-in ones first, then the others by name, each with its identifier and how many
    /// entries it holds.
    fn query<'q, O>(
        ids: Option<&'q [ReferentialId]>,
        offset: usize,
        size: Option<NonZeroUsize>,
    ) -> QueryAs<'q, Postgres, O, PgArguments>
    where
        O: for<'r> FromRow<'r, PgRow>,
    {
        sqlx::query_as(
            "SELECT id, builtin, name, shape, \
             (SELECT count(*) FROM referential_entries WHERE referential_id = referentials.id) AS size \
             FROM referentials WHERE ($1::bigint[] IS NULL OR id = ANY($1)) \
             ORDER BY builtin NULLS LAST, name LIMIT $2 OFFSET $3",
        )
        .bind(ids)
        .bind(size.map(|size| size.get().to_sql()))
        .bind(offset.to_sql())
    }

    /// The referential `id`, locked until the transaction ends. Fails with [`Error::NotFound`] when it does not exist.
    async fn lock(id: ReferentialId, database: &mut impl Connection) -> Result<Self, Error> {
        sqlx::query_as("SELECT builtin, name, shape FROM referentials WHERE id = $1 FOR UPDATE")
            .bind(id)
            .fetch_optional(database.executor())
            .await?
            .ok_or(Error::NotFound)
    }
}

impl FromRow<'_, PgRow> for Referential {
    fn from_row(row: &PgRow) -> Result<Self, sqlx::Error> {
        let kind = match (row.try_get("builtin")?, row.try_get("name")?) {
            (Some(builtin), None) => ReferentialKind::Builtin(builtin),
            (None, Some(name)) => ReferentialKind::User(name),
            _ => {
                return Err(sqlx::Error::ColumnDecode {
                    index: "builtin".to_owned(),
                    source: "a referential is either built in or named".into(),
                });
            }
        };

        Ok(Self {
            kind,
            shape: row.try_get("shape")?,
        })
    }
}

impl Identity for Referential {
    type Id = ReferentialId;
}

impl Expandable for Referential {
    type Metadata = ReferentialMetadata;
}

impl Entity for Referential {
    type New = Validated<Self>;
    type Patch = ReferentialPatch;

    /// Rejects a plain referential the user created.
    fn validate(self) -> Result<Validated<Self>, Error> {
        if matches!(self.kind, ReferentialKind::User(_)) && self.shape == ReferentialShape::Plain {
            return Err(ReferentialError::Plain.into());
        }

        Ok(Validated::new(self))
    }
}

impl Entry {
    /// The query reading the entries as `O`, only those of `filter` and of `ids` when set, and at most `size` of them
    /// from the `offset`-th when set, each referential's entries in their order, each with its identifier and how
    /// many items use it.
    fn query<'q, O>(
        filter: EntryFilter,
        ids: Option<&'q [EntryId]>,
        offset: usize,
        size: Option<NonZeroUsize>,
    ) -> QueryAs<'q, Postgres, O, PgArguments>
    where
        O: for<'r> FromRow<'r, PgRow>,
    {
        sqlx::query_as(
            "SELECT id, referential_id, name, shape, code, shade, \
             (SELECT count(*) FROM materials WHERE category_id = referential_entries.id) \
             + (SELECT count(*) FROM filaments WHERE kind_id = referential_entries.id) AS uses \
             FROM referential_entries \
             WHERE ($1::bigint IS NULL OR referential_id = $1) AND ($2::bigint[] IS NULL OR id = ANY($2)) \
             ORDER BY referential_id, position, id LIMIT $3 OFFSET $4",
        )
        .bind(filter.referential_id)
        .bind(ids)
        .bind(size.map(|size| size.get().to_sql()))
        .bind(offset.to_sql())
    }
}

impl FromRow<'_, PgRow> for Entry {
    fn from_row(row: &PgRow) -> Result<Self, sqlx::Error> {
        let shape =
            EntryShape::new(row.try_get("shape")?, row.try_get("code")?, row.try_get("shade")?).map_err(|error| {
                sqlx::Error::ColumnDecode {
                    index: "shape".to_owned(),
                    source: Box::new(error),
                }
            })?;

        Ok(Self {
            referential_id: row.try_get("referential_id")?,
            name: row.try_get("name")?,
            shape,
        })
    }
}

impl Identity for Entry {
    type Id = EntryId;
}

impl Expandable for Entry {
    type Metadata = EntryMetadata;
}

impl Entity for Entry {
    type New = NewEntry;
    type Patch = EntryPatch;
}

impl EntryId {
    /// The items using this entry; none for an unknown entry.
    pub async fn uses(self, database: &mut impl Connection) -> Result<Vec<EntryUse>, Error> {
        let uses = sqlx::query_as(
            "SELECT 'material' AS item, id AS item_id, name FROM materials WHERE category_id = $1 \
             UNION ALL SELECT 'filament', id, brand || ' ' || colour FROM filaments WHERE kind_id = $1 \
             ORDER BY item, name",
        )
        .bind(self)
        .fetch_all(database.executor())
        .await?;

        Ok(uses)
    }
}

impl<R: Builtin> EntryRef<R> {
    /// The identifier of the entry this refers to, an entry given by name being added to the referential first,
    /// coded, when it has none. Fails as [`Repository::insert`] does.
    pub async fn id(&self, database: &mut impl Connection) -> Result<EntryId<R>, Error> {
        let name = match self {
            Self::Id(id) => return Ok(*id),
            Self::Name(name) => name,
        };

        let mut transaction = database.begin().await?;

        let id = sqlx::query_scalar("SELECT id FROM referential_entries WHERE builtin = $1 AND name = $2")
            .bind(R::REFERENTIAL)
            .bind(name)
            .fetch_optional(transaction.executor())
            .await?;

        let id = match id {
            Some(id) => id,
            None => {
                let referential_id = sqlx::query_scalar("SELECT id FROM referentials WHERE builtin = $1")
                    .bind(R::REFERENTIAL)
                    .fetch_one(transaction.executor())
                    .await?;

                let new = NewEntry {
                    referential_id,
                    name: name.clone(),
                    code: None,
                    shade: None,
                };

                EntryId::new(Repository::<Entry>::insert(&mut transaction, &new).await?.id.get())
            }
        };

        transaction.commit().await?;

        Ok(id)
    }
}

impl<C: Connection> ReadOnlyRepository<Referential> for C {
    type Filter = ();

    async fn find(&mut self, (): ()) -> Result<Vec<Record<Referential>>, Error> {
        Ok(Referential::query(None, 0, None).fetch_all(self.executor()).await?)
    }

    async fn fetch_by_id(&mut self, id: ReferentialId) -> Result<Record<Referential>, Error> {
        Referential::query(Some(&[id]), 0, None)
            .fetch_optional(self.executor())
            .await?
            .ok_or(Error::NotFound)
    }

    async fn fetch_many(&mut self, ids: &[ReferentialId]) -> Result<Vec<Record<Referential>>, Error> {
        Ok(Referential::query(Some(ids), 0, None)
            .fetch_all(self.executor())
            .await?)
    }

    async fn count(&mut self) -> Result<usize, Error> {
        let count = sqlx::query_scalar("SELECT count(*) FROM referentials")
            .fetch_one(self.executor())
            .await?;

        usize::from_sql(count)
    }

    async fn fetch_scan(&mut self, offset: usize, size: NonZeroUsize) -> Result<Vec<Record<Referential>>, Error> {
        Ok(Referential::query(None, offset, Some(size))
            .fetch_all(self.executor())
            .await?)
    }
}

impl<C: Connection> ReadOnlyRepository<Expanded<Referential>> for C {
    type Filter = ();

    async fn find(&mut self, (): ()) -> Result<Vec<Record<Expanded<Referential>>>, Error> {
        Ok(Referential::query(None, 0, None).fetch_all(self.executor()).await?)
    }

    async fn fetch_by_id(&mut self, id: ReferentialId) -> Result<Record<Expanded<Referential>>, Error> {
        Referential::query(Some(&[id]), 0, None)
            .fetch_optional(self.executor())
            .await?
            .ok_or(Error::NotFound)
    }

    async fn fetch_many(&mut self, ids: &[ReferentialId]) -> Result<Vec<Record<Expanded<Referential>>>, Error> {
        Ok(Referential::query(Some(ids), 0, None)
            .fetch_all(self.executor())
            .await?)
    }

    async fn count(&mut self) -> Result<usize, Error> {
        ReadOnlyRepository::<Referential>::count(self).await
    }

    async fn fetch_scan(
        &mut self,
        offset: usize,
        size: NonZeroUsize,
    ) -> Result<Vec<Record<Expanded<Referential>>>, Error> {
        Ok(Referential::query(None, offset, Some(size))
            .fetch_all(self.executor())
            .await?)
    }
}

impl<C: Connection> Repository<Referential> for C {
    /// Stores a new referential the user created, without entries. Fails with [`Error::InvalidValue`] for a built-in
    /// referential, and [`Error::UniqueViolation`] when another referential has its name.
    async fn insert(&mut self, new: &Validated<Referential>) -> Result<Record<Referential>, Error> {
        let ReferentialKind::User(name) = &new.kind else {
            return Err(ReferentialError::Builtin.into());
        };

        let id = sqlx::query_scalar("INSERT INTO referentials (name, shape) VALUES ($1, $2) RETURNING id")
            .bind(name)
            .bind(new.shape)
            .fetch_one(self.executor())
            .await?;

        Ok(Record {
            id,
            data: Referential::clone(new),
        })
    }

    /// Renames a referential the user created; its shape is kept. Fails with [`Error::NotFound`] when it does not
    /// exist, [`Error::InvalidValue`] when it is built in, and [`Error::UniqueViolation`] when another referential
    /// has the name.
    async fn update(&mut self, id: ReferentialId, patch: ReferentialPatch) -> Result<Record<Referential>, Error> {
        let mut transaction = self.begin().await?;
        let stored = Referential::lock(id, &mut transaction).await?;

        let ReferentialKind::User(stored_name) = stored.kind else {
            return Err(ReferentialError::Builtin.into());
        };

        let name = patch.name.unwrap_or(stored_name);

        let referential = Referential {
            kind: ReferentialKind::User(name.clone()),
            shape: stored.shape,
        }
        .validate()?;

        sqlx::query("UPDATE referentials SET name = $2 WHERE id = $1")
            .bind(id)
            .bind(&name)
            .execute(transaction.executor())
            .await?;

        transaction.commit().await?;

        Ok(Record {
            id,
            data: referential.into_inner(),
        })
    }

    /// Deletes a referential the user created and its entries for good. Fails with [`Error::NotFound`] when it does
    /// not exist, and [`Error::InvalidValue`] when it is built in.
    async fn delete(&mut self, id: ReferentialId) -> Result<(), Error> {
        let mut transaction = self.begin().await?;

        if let ReferentialKind::Builtin(_) = Referential::lock(id, &mut transaction).await?.kind {
            return Err(ReferentialError::Builtin.into());
        }

        sqlx::query("DELETE FROM referentials WHERE id = $1")
            .bind(id)
            .execute(transaction.executor())
            .await?;

        transaction.commit().await?;

        Ok(())
    }
}

impl<C: Connection> ReadOnlyRepository<Entry> for C {
    type Filter = EntryFilter;

    async fn find(&mut self, filter: EntryFilter) -> Result<Vec<Record<Entry>>, Error> {
        Ok(Entry::query(filter, None, 0, None).fetch_all(self.executor()).await?)
    }

    async fn fetch_by_id(&mut self, id: EntryId) -> Result<Record<Entry>, Error> {
        Entry::query(EntryFilter::default(), Some(&[id]), 0, None)
            .fetch_optional(self.executor())
            .await?
            .ok_or(Error::NotFound)
    }

    async fn fetch_many(&mut self, ids: &[EntryId]) -> Result<Vec<Record<Entry>>, Error> {
        Ok(Entry::query(EntryFilter::default(), Some(ids), 0, None)
            .fetch_all(self.executor())
            .await?)
    }

    async fn count(&mut self) -> Result<usize, Error> {
        let count = sqlx::query_scalar("SELECT count(*) FROM referential_entries")
            .fetch_one(self.executor())
            .await?;

        usize::from_sql(count)
    }

    async fn fetch_scan(&mut self, offset: usize, size: NonZeroUsize) -> Result<Vec<Record<Entry>>, Error> {
        Ok(Entry::query(EntryFilter::default(), None, offset, Some(size))
            .fetch_all(self.executor())
            .await?)
    }
}

impl<C: Connection> ReadOnlyRepository<Expanded<Entry>> for C {
    type Filter = EntryFilter;

    async fn find(&mut self, filter: EntryFilter) -> Result<Vec<Record<Expanded<Entry>>>, Error> {
        Ok(Entry::query(filter, None, 0, None).fetch_all(self.executor()).await?)
    }

    async fn fetch_by_id(&mut self, id: EntryId) -> Result<Record<Expanded<Entry>>, Error> {
        Entry::query(EntryFilter::default(), Some(&[id]), 0, None)
            .fetch_optional(self.executor())
            .await?
            .ok_or(Error::NotFound)
    }

    async fn fetch_many(&mut self, ids: &[EntryId]) -> Result<Vec<Record<Expanded<Entry>>>, Error> {
        Ok(Entry::query(EntryFilter::default(), Some(ids), 0, None)
            .fetch_all(self.executor())
            .await?)
    }

    async fn count(&mut self) -> Result<usize, Error> {
        ReadOnlyRepository::<Entry>::count(self).await
    }

    async fn fetch_scan(&mut self, offset: usize, size: NonZeroUsize) -> Result<Vec<Record<Expanded<Entry>>>, Error> {
        Ok(Entry::query(EntryFilter::default(), None, offset, Some(size))
            .fetch_all(self.executor())
            .await?)
    }
}

impl<C: Connection> Repository<Entry> for C {
    /// Stores a new entry after its referential's other entries, coded from its name when its referential gives codes
    /// and it has none. Fails with [`Error::NotFound`] when its referential does not exist, [`Error::InvalidValue`]
    /// when it breaks a rule of its referential's shape or its name cannot make a code, and
    /// [`Error::UniqueViolation`] when another entry of its referential has its name or code.
    async fn insert(&mut self, new: &NewEntry) -> Result<Record<Entry>, Error> {
        let mut transaction = self.begin().await?;

        // Locking the referential lets one entry at a time take a code and a position among its entries.
        let referential = Referential::lock(new.referential_id, &mut transaction).await?;

        let code = match &new.code {
            None if referential.shape != ReferentialShape::Plain => {
                let taken: HashSet<Code> = sqlx::query_scalar(
                    "SELECT code FROM referential_entries WHERE referential_id = $1 AND code IS NOT NULL",
                )
                .bind(new.referential_id)
                .fetch_all(transaction.executor())
                .await?
                .into_iter()
                .collect();

                Some(referential.abbreviate(&new.name, &taken)?)
            }
            code => code.clone(),
        };

        let entry = Entry {
            referential_id: new.referential_id,
            name: new.name.clone(),
            shape: EntryShape::new(referential.shape, code, new.shade.clone())?,
        };

        let builtin = match referential.kind {
            ReferentialKind::Builtin(builtin) => Some(builtin),
            ReferentialKind::User(_) => None,
        };

        let id = sqlx::query_scalar(
            "INSERT INTO referential_entries (referential_id, shape, builtin, position, name, code, shade) \
             VALUES ($1, $2, $3, \
             (SELECT coalesce(max(position), 0) + 1 FROM referential_entries WHERE referential_id = $1), $4, $5, $6) \
             RETURNING id",
        )
        .bind(entry.referential_id)
        .bind(entry.shape.shape())
        .bind(builtin)
        .bind(&entry.name)
        .bind(entry.shape.code())
        .bind(entry.shape.shade())
        .fetch_one(transaction.executor())
        .await?;

        transaction.commit().await?;

        Ok(Record { id, data: entry })
    }

    /// Changes the fields of the entry `id` that `patch` holds and keeps the others. Fails with [`Error::NotFound`]
    /// when it does not exist, [`Error::InvalidValue`] when it would break a rule of its referential's shape, and
    /// [`Error::UniqueViolation`] when another entry of its referential has its name or code.
    async fn update(&mut self, id: EntryId, patch: EntryPatch) -> Result<Record<Entry>, Error> {
        let mut transaction = self.begin().await?;

        let stored: Record<Entry> = sqlx::query_as(
            "SELECT id, referential_id, name, shape, code, shade FROM referential_entries WHERE id = $1 FOR UPDATE",
        )
        .bind(id)
        .fetch_optional(transaction.executor())
        .await?
        .ok_or(Error::NotFound)?;

        let stored = stored.data;

        let entry = Entry {
            referential_id: stored.referential_id,
            name: patch.name.unwrap_or(stored.name),
            shape: EntryShape::new(
                stored.shape.shape(),
                patch.code.or_else(|| stored.shape.code().cloned()),
                patch.shade.unwrap_or_else(|| stored.shape.shade().cloned()),
            )?,
        };

        sqlx::query("UPDATE referential_entries SET name = $2, code = $3, shade = $4 WHERE id = $1")
            .bind(id)
            .bind(&entry.name)
            .bind(entry.shape.code())
            .bind(entry.shape.shade())
            .execute(transaction.executor())
            .await?;

        transaction.commit().await?;

        Ok(Record { id, data: entry })
    }

    /// Deletes the entry `id` for good; the items using it keep the field it filled, emptied. Fails with
    /// [`Error::NotFound`] when it does not exist.
    async fn delete(&mut self, id: EntryId) -> Result<(), Error> {
        let result = sqlx::query("DELETE FROM referential_entries WHERE id = $1")
            .bind(id)
            .execute(self.executor())
            .await?;

        if result.rows_affected() == 0 {
            return Err(Error::NotFound);
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use sqlx::PgPool;

    use super::*;

    fn code(text: &str) -> Code {
        Code::new(text).unwrap()
    }

    fn shade() -> Shade {
        Shade::new("#6f4e37").unwrap()
    }

    #[test]
    fn an_entry_holds_what_its_referentials_shape_requires() {
        use ReferentialShape::{Code as Coded, Colour, Plain};

        assert_eq!(EntryShape::new(Plain, None, None), Ok(EntryShape::Plain));
        assert_eq!(
            EntryShape::new(Coded, Some(code("LUM")), None),
            Ok(EntryShape::Code(code("LUM")))
        );
        assert_eq!(
            EntryShape::new(Colour, Some(code("CA")), Some(shade())),
            Ok(EntryShape::Colour {
                code: code("CA"),
                shade: Some(shade())
            })
        );
        assert_eq!(
            EntryShape::new(Colour, Some(code("CA")), None).map(|shape| shape.shape()),
            Ok(Colour)
        );
        assert_eq!(
            EntryShape::new(Plain, Some(code("BOI")), None),
            Err(EntryError::UnexpectedCode)
        );
        assert_eq!(EntryShape::new(Coded, None, None), Err(EntryError::MissingCode));
        assert_eq!(
            EntryShape::new(Coded, Some(code("LUM")), Some(shade())),
            Err(EntryError::UnexpectedShade)
        );
        assert_eq!(
            EntryShape::new(Plain, None, Some(shade())),
            Err(EntryError::UnexpectedShade)
        );
    }

    #[test]
    fn only_built_in_referentials_are_plain() {
        let couleur = |shape| Referential {
            kind: ReferentialKind::User(NonBlank::new("Couleur").unwrap()),
            shape,
        };

        assert!(couleur(ReferentialShape::Colour).validate().is_ok());
        assert!(couleur(ReferentialShape::Code).validate().is_ok());
        assert!(matches!(
            couleur(ReferentialShape::Plain).validate(),
            Err(Error::InvalidValue(_))
        ));
        assert!(
            Referential {
                kind: ReferentialKind::Builtin(BuiltinReferential::MaterialCategory),
                shape: ReferentialShape::Plain,
            }
            .validate()
            .is_ok()
        );
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn the_schema_keeps_entries_to_their_referentials_shape_and_fields_to_their_referential(pool: PgPool) {
        let insert = |builtin: &'static str, code: Option<&'static str>, shade: Option<&'static str>| {
            sqlx::query(
                "INSERT INTO referential_entries (referential_id, shape, builtin, position, name, code, shade) \
                 SELECT id, shape, builtin, 1, 'Lumen', $2, $3 FROM referentials WHERE builtin = $1::builtin_referential",
            )
            .bind(builtin)
            .bind(code)
            .bind(shade)
            .execute(&pool)
        };

        assert!(
            insert("collection", None, None).await.is_err(),
            "a code referential needs codes"
        );
        assert!(
            insert("material_category", Some("LUM"), None).await.is_err(),
            "a plain one has none"
        );
        assert!(
            insert("collection", Some("LUM"), Some("#000000")).await.is_err(),
            "nor a shade"
        );
        assert!(insert("collection", Some("LUM"), None).await.is_ok());

        let wrong_shape = sqlx::query(
            "INSERT INTO referential_entries (referential_id, shape, position, name) \
             SELECT id, 'plain', 1, 'Bois' FROM referentials WHERE builtin = 'collection'",
        )
        .execute(&pool)
        .await;

        assert!(wrong_shape.is_err(), "an entry has its referential's shape");

        let foreign_category = sqlx::query(
            "INSERT INTO materials (name, category_id, unit) \
             SELECT 'Douille E14', id, 'piece' FROM referential_entries WHERE builtin = 'collection'",
        )
        .execute(&pool)
        .await;

        assert!(
            matches!(
                Error::from(foreign_category.unwrap_err()),
                Error::ForeignKeyViolation { .. }
            ),
            "a material's category is a material category"
        );
    }
}
