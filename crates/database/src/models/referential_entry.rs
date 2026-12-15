//! The entries of the referentials, such as the collection Lumen or Café of Couleur, and the references fields hold
//! to them.

use std::{collections::HashSet, marker::PhantomData, num::NonZeroUsize};

use derive_more::Deref;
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
    Connection, Entity, Error, Executor, Expandable, Expanded, Handle, Identity, ReadOnlyRepository, Record,
    Repository, SqlCompat,
    handle::AsRepository,
    models::{
        Builtin, BuiltinReferential, ProductVariant, Referential, ReferentialId, ReferentialKind, ReferentialShape,
    },
    types::{Code, NonBlank, Shade},
};

/// Why an entry breaks a rule of its referential's shape, or cannot be deleted as asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ReferentialEntryError {
    /// Only the entries of a code or colour referential have a code.
    #[error("the referential gives its entries no code")]
    UnexpectedCode,
    /// The entries of a code or colour referential each have a code.
    #[error("the referential gives each of its entries a code")]
    MissingCode,
    /// Only the entries of a colour referential have a shade.
    #[error("the referential gives its entries no shade")]
    UnexpectedShade,
    /// Items use the entry of a built-in referential to delete, and no replacement takes its place.
    #[error("items use the entry, which needs a replacement to be deleted")]
    InUse,
    /// The replacement of a deleted entry is not another entry of its referential.
    #[error("the replacement is not another entry of the deleted entry's referential")]
    UnknownReplacement,
    /// Only the entries of a built-in referential take a replacement when deleted.
    #[error("the value of an attribute takes no replacement")]
    UnexpectedReplacement,
}

/// Any of the referentials, for an identifier that names an entry without saying of which referential.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AnyReferential {}

/// The identifier of an entry of the built-in referential `R`, which no field of another referential takes; of an
/// entry of any referential when `R` is left out. No two entries share an identifier, whatever their referentials.
#[derive(Deref)]
#[derive_where(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(transparent, bound = ""))]
pub struct ReferentialEntryId<R = AnyReferential> {
    #[deref]
    id: i64,
    #[cfg_attr(feature = "serde", serde(skip))]
    _marker: PhantomData<fn() -> R>,
}

impl<R> ReferentialEntryId<R> {
    /// The identifier `id` of an entry of the referential `R`.
    pub const fn new(id: i64) -> Self {
        Self {
            id,
            _marker: PhantomData,
        }
    }
}

#[cfg(feature = "utoipa")]
impl<R> utoipa::PartialSchema for ReferentialEntryId<R> {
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
impl<R> utoipa::ToSchema for ReferentialEntryId<R> {
    fn name() -> std::borrow::Cow<'static, str> {
        "ReferentialEntryId".into()
    }
}

impl<R> Type<Postgres> for ReferentialEntryId<R> {
    fn type_info() -> PgTypeInfo {
        <i64 as Type<Postgres>>::type_info()
    }
}

impl<R> PgHasArrayType for ReferentialEntryId<R> {
    fn array_type_info() -> PgTypeInfo {
        i64::array_type_info()
    }
}

impl<R> Encode<'_, Postgres> for ReferentialEntryId<R> {
    fn encode_by_ref(&self, buffer: &mut PgArgumentBuffer) -> Result<IsNull, BoxDynError> {
        <i64 as Encode<Postgres>>::encode_by_ref(&self.id, buffer)
    }
}

impl<'r, R> Decode<'r, Postgres> for ReferentialEntryId<R> {
    fn decode(value: PgValueRef<'r>) -> Result<Self, BoxDynError> {
        Ok(Self::new(<i64 as Decode<Postgres>>::decode(value)?))
    }
}

/// The OpenAPI description of a reference to an entry, the same for every built-in referential.
#[cfg(feature = "utoipa")]
pub(crate) mod schema {
    use crate::{models::ReferentialEntryId, types::NonBlank};

    /// An entry a field takes from its referential: an existing one by its identifier, or one by its name, added to
    /// the referential when it has none.
    #[derive(utoipa::ToSchema)]
    #[schema(rename_all = "snake_case")]
    #[allow(dead_code)]
    pub(crate) enum ReferentialEntryRef {
        /// The entry of the referential with this identifier.
        Id(ReferentialEntryId),
        /// The entry of the referential with this name.
        Name(NonBlank),
    }
}

/// An entry a field takes from the built-in referential `R`: an existing one by its identifier, or one by its name,
/// added to the referential when it has none.
#[derive_where(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Deserialize), serde(rename_all = "snake_case", bound = ""))]
pub enum ReferentialEntryRef<R> {
    /// The entry of the referential with this identifier.
    Id(ReferentialEntryId<R>),
    /// The entry of the referential with this name.
    Name(NonBlank),
}

/// What an entry holds beside its name, as its referential's shape requires.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReferentialEntryShape {
    /// Nothing else, in a plain referential.
    Plain,
    /// Its code for SKUs, unique within its referential.
    Code(Code),
    /// Its code for SKUs, unique within its referential, and the shade of the colour when known.
    Colour { code: Code, shade: Option<Shade> },
}

impl ReferentialEntryShape {
    /// What an entry of a referential of shape `shape` holds with `code` and `shade`. Fails with
    /// [`ReferentialEntryError::UnexpectedCode`] for a code in a plain referential,
    /// [`ReferentialEntryError::MissingCode`] without a code in another one, and
    /// [`ReferentialEntryError::UnexpectedShade`] for a shade outside a colour referential.
    pub fn new(
        shape: ReferentialShape,
        code: Option<Code>,
        shade: Option<Shade>,
    ) -> Result<Self, ReferentialEntryError> {
        match (shape, code, shade) {
            (ReferentialShape::Plain, Some(_), _) => Err(ReferentialEntryError::UnexpectedCode),
            (ReferentialShape::Code | ReferentialShape::Colour, None, _) => Err(ReferentialEntryError::MissingCode),
            (ReferentialShape::Plain | ReferentialShape::Code, _, Some(_)) => {
                Err(ReferentialEntryError::UnexpectedShade)
            }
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
pub struct ReferentialEntry {
    /// The referential it belongs to.
    pub referential_id: ReferentialId,
    /// Unique within its referential.
    pub name: NonBlank,
    pub shape: ReferentialEntryShape,
}

/// What creates an entry of a referential: one without a code in a code or colour referential gets one made from its
/// name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewReferentialEntry {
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
pub struct ReferentialEntryPatch {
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
pub struct ReferentialEntryFilter {
    pub referential_id: Option<ReferentialId>,
}

impl ReferentialEntryFilter {
    /// The entries of the referential `referential_id`.
    pub fn from_referential(referential_id: ReferentialId) -> Self {
        Self::default().with_referential(referential_id)
    }

    /// This filter narrowed to the entries of the referential `referential_id`.
    pub const fn with_referential(mut self, referential_id: ReferentialId) -> Self {
        self.referential_id = Some(referential_id);
        self
    }
}

/// What takes the place of an entry being deleted.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Deserialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::IntoParams), into_params(parameter_in = Query))]
pub struct ReferentialEntryDeletionQuery {
    /// Another entry of the same built-in referential, which every item using the deleted entry takes instead.
    /// Required when items use an entry of a built-in referential; refused for the value of an attribute.
    pub replacement_id: Option<ReferentialEntryId>,
}

/// How many items use an entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, FromRow)]
pub struct ReferentialEntryMetadata {
    #[sqlx(try_from = "i64")]
    pub uses: u64,
}

/// An item using an entry, such as a material of a material category, or using a referential, such as a product
/// version's option of an attribute.
#[derive(Debug, Clone, PartialEq, Eq, FromRow)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct ReferentialEntryUse {
    /// The kind of item, such as `material`.
    pub item: String,
    /// The item's identifier among the items of its kind.
    pub item_id: i64,
    /// The item's name.
    pub name: String,
}

impl ReferentialEntry {
    /// The query reading the entries, only those of `filter` and of `ids` when set, and at most `size` of them from
    /// the `offset`-th when set, each referential's entries in their order.
    fn query(
        filter: ReferentialEntryFilter,
        ids: Option<&[ReferentialEntryId]>,
        offset: usize,
        size: Option<NonZeroUsize>,
    ) -> QueryAs<'_, Postgres, Record<Self>, PgArguments> {
        sqlx::query_as(
            "SELECT id, referential_id, name, shape, code, shade FROM referential_entries \
             WHERE ($1::bigint IS NULL OR referential_id = $1) AND ($2::bigint[] IS NULL OR id = ANY($2)) \
             ORDER BY referential_id, position, id LIMIT $3 OFFSET $4",
        )
        .bind(filter.referential_id)
        .bind(ids)
        .bind(size.map(|size| size.get().to_sql()))
        .bind(offset.to_sql())
    }
}

impl Expanded<ReferentialEntry> {
    /// The query reading the entries as [`ReferentialEntry::query`] does, each with how many items use it.
    fn query(
        filter: ReferentialEntryFilter,
        ids: Option<&[ReferentialEntryId]>,
        offset: usize,
        size: Option<NonZeroUsize>,
    ) -> QueryAs<'_, Postgres, Record<Self>, PgArguments> {
        sqlx::query_as(
            "SELECT id, referential_id, name, shape, code, shade, \
             (SELECT count(*) FROM materials WHERE category_id = referential_entries.id) \
             + (SELECT count(*) FROM filaments WHERE kind_id = referential_entries.id) \
             + (SELECT count(*) FROM products \
                WHERE category_id = referential_entries.id OR collection_id = referential_entries.id) \
             + (SELECT count(*) FROM product_version_files WHERE file_type_id = referential_entries.id) \
             + (SELECT count(*) FROM product_version_option_values WHERE entry_id = referential_entries.id) \
             + (SELECT count(*) FROM product_variant_values WHERE entry_id = referential_entries.id) AS uses \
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

impl FromRow<'_, PgRow> for ReferentialEntry {
    fn from_row(row: &PgRow) -> Result<Self, sqlx::Error> {
        let shape = ReferentialEntryShape::new(row.try_get("shape")?, row.try_get("code")?, row.try_get("shade")?)
            .map_err(|error| sqlx::Error::ColumnDecode {
                index: "shape".to_owned(),
                source: Box::new(error),
            })?;

        Ok(Self {
            referential_id: row.try_get("referential_id")?,
            name: row.try_get("name")?,
            shape,
        })
    }
}

impl Identity for ReferentialEntry {
    type Id = ReferentialEntryId;
}

impl Expandable for ReferentialEntry {
    type Metadata = ReferentialEntryMetadata;
}

impl Entity for ReferentialEntry {
    type New = NewReferentialEntry;
    type Patch = ReferentialEntryPatch;
}

impl<C: Connection> Handle<'_, C, ReferentialEntry, AsRepository> {
    /// The identifier of the entry `entry` refers to, an entry given by name being added to its referential first,
    /// coded, when it has none. Fails as [`Repository::insert`] does.
    pub async fn resolve<R: Builtin>(mut self, entry: &ReferentialEntryRef<R>) -> Result<ReferentialEntryId<R>, Error> {
        let name = match entry {
            ReferentialEntryRef::Id(id) => return Ok(*id),
            ReferentialEntryRef::Name(name) => name,
        };

        let mut transaction = self.begin().await?;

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

                let new = NewReferentialEntry {
                    referential_id,
                    name: name.clone(),
                    code: None,
                    shade: None,
                };

                ReferentialEntryId::new(*transaction.repository::<ReferentialEntry>().insert(&new).await?.id)
            }
        };

        transaction.commit().await?;

        Ok(id)
    }

    /// The items using the entry `id`, by kind then name, such as the materials of a material category, or the options
    /// using a value and the variants taking it; none for an unknown entry.
    pub async fn uses(mut self, id: ReferentialEntryId) -> Result<Vec<ReferentialEntryUse>, Error> {
        let uses = sqlx::query_as(concat!(
            "SELECT 'material' AS item, id AS item_id, name FROM materials WHERE category_id = $1 \
             UNION ALL SELECT 'filament', id, brand || ' ' || colour FROM filaments WHERE kind_id = $1 \
             UNION ALL SELECT 'product', products.id, concat_ws(' ', category.name, collection.name, products.name) \
             FROM products \
             JOIN referential_entries AS category ON category.id = products.category_id \
             JOIN referential_entries AS collection ON collection.id = products.collection_id \
             WHERE products.category_id = $1 OR products.collection_id = $1 \
             UNION ALL SELECT 'product_version_file', product_version_files.file_id, files.name FROM product_version_files \
             JOIN files ON files.id = product_version_files.file_id WHERE product_version_files.file_type_id = $1 \
             UNION ALL ",
            "SELECT item, item_id, name FROM product_version_option_uses \
             WHERE item_id IN (SELECT option_id FROM product_version_option_values WHERE entry_id = $1) \
             UNION ALL SELECT DISTINCT item, item_id, name FROM product_variant_uses WHERE entry_id = $1 \
             ORDER BY item, name",
        ))
        .bind(id)
        .fetch_all(self.executor())
        .await?;

        Ok(uses)
    }

    /// Fails with [`Error::NotFound`] when the referential `referential_id` has no entry `id`.
    pub async fn ensure_of(mut self, referential_id: ReferentialId, id: ReferentialEntryId) -> Result<(), Error> {
        let exists =
            sqlx::query_scalar("SELECT EXISTS (SELECT FROM referential_entries WHERE id = $1 AND referential_id = $2)")
                .bind(id)
                .bind(referential_id)
                .fetch_one(self.executor())
                .await?;

        if exists { Ok(()) } else { Err(Error::NotFound) }
    }

    /// Deletes the entry `id` for good and returns the storage keys of the files it removes. The items using an entry
    /// of a built-in referential take the replacement `replacement_id` instead; the variants taking the value of an
    /// attribute are deleted, with their photos unless something else holds them. Fails with [`Error::NotFound`] when
    /// the entry does not exist, [`Error::InvalidValue`] when items use an entry of a built-in referential and no
    /// replacement is given, when the replacement is not another entry of its referential, or when one is given for
    /// the value of an attribute, and [`Error::UniqueViolation`] when the replacement would make two products or two
    /// filaments alike. After the outermost transaction commits, check which keys are still kept before discarding
    /// contents.
    pub async fn delete_with_removed_file_keys(
        mut self,
        id: ReferentialEntryId,
        replacement_id: Option<ReferentialEntryId>,
    ) -> Result<Vec<String>, Error> {
        let mut transaction = self.begin().await?;

        let (referential_id, builtin): (ReferentialId, Option<BuiltinReferential>) =
            sqlx::query_as("SELECT referential_id, builtin FROM referential_entries WHERE id = $1 FOR UPDATE")
                .bind(id)
                .fetch_optional(transaction.executor())
                .await?
                .ok_or(Error::NotFound)?;

        let removed_file_keys = match (builtin, replacement_id) {
            (None, None) => transaction.repository::<ProductVariant>().delete_taking(&[id]).await?,
            (None, Some(_)) => return Err(ReferentialEntryError::UnexpectedReplacement.into()),
            (Some(_), None) => {
                let uses = transaction
                    .repository::<Expanded<ReferentialEntry>>()
                    .fetch_by_id(id)
                    .await?
                    .data
                    .metadata
                    .uses;

                if uses > 0 {
                    return Err(ReferentialEntryError::InUse.into());
                }

                Vec::new()
            }
            (Some(_), Some(replacement_id)) => {
                if replacement_id == id {
                    return Err(ReferentialEntryError::UnknownReplacement.into());
                }

                transaction
                    .repository::<ReferentialEntry>()
                    .ensure_of(referential_id, replacement_id)
                    .await
                    .map_err(|error| match error {
                        Error::NotFound => ReferentialEntryError::UnknownReplacement.into(),
                        error => error,
                    })?;

                for query in [
                    "UPDATE materials SET category_id = $2 WHERE category_id = $1",
                    "UPDATE filaments SET kind_id = $2 WHERE kind_id = $1",
                    "UPDATE products SET category_id = $2 WHERE category_id = $1",
                    "UPDATE products SET collection_id = $2 WHERE collection_id = $1",
                    "UPDATE product_version_files SET file_type_id = $2 WHERE file_type_id = $1",
                ] {
                    sqlx::query(query)
                        .bind(id)
                        .bind(replacement_id)
                        .execute(transaction.executor())
                        .await?;
                }

                Vec::new()
            }
        };

        sqlx::query("DELETE FROM referential_entries WHERE id = $1")
            .bind(id)
            .execute(transaction.executor())
            .await?;

        transaction.commit().await?;

        Ok(removed_file_keys)
    }
}

impl<C: Connection> Handle<'_, C, Expanded<ReferentialEntry>, AsRepository> {
    /// The entry `id` of the referential `referential_id`. Fails with [`Error::NotFound`] when the referential has no
    /// such entry.
    pub async fn fetch_of(
        mut self,
        referential_id: ReferentialId,
        id: ReferentialEntryId,
    ) -> Result<Record<Expanded<ReferentialEntry>>, Error> {
        Expanded::<ReferentialEntry>::query(
            ReferentialEntryFilter::from_referential(referential_id),
            Some(&[id]),
            0,
            None,
        )
        .fetch_optional(self.executor())
        .await?
        .ok_or(Error::NotFound)
    }
}

impl<C: Connection> ReadOnlyRepository<ReferentialEntry> for C {
    type Filter = ReferentialEntryFilter;

    async fn find(&mut self, filter: ReferentialEntryFilter) -> Result<Vec<Record<ReferentialEntry>>, Error> {
        Ok(ReferentialEntry::query(filter, None, 0, None)
            .fetch_all(self.executor())
            .await?)
    }

    async fn fetch_by_id(&mut self, id: ReferentialEntryId) -> Result<Record<ReferentialEntry>, Error> {
        ReferentialEntry::query(ReferentialEntryFilter::default(), Some(&[id]), 0, None)
            .fetch_optional(self.executor())
            .await?
            .ok_or(Error::NotFound)
    }

    async fn fetch_many(&mut self, ids: &[ReferentialEntryId]) -> Result<Vec<Record<ReferentialEntry>>, Error> {
        Ok(
            ReferentialEntry::query(ReferentialEntryFilter::default(), Some(ids), 0, None)
                .fetch_all(self.executor())
                .await?,
        )
    }

    async fn count(&mut self) -> Result<usize, Error> {
        let count = sqlx::query_scalar("SELECT count(*) FROM referential_entries")
            .fetch_one(self.executor())
            .await?;

        usize::from_sql(count)
    }

    async fn fetch_scan(&mut self, offset: usize, size: NonZeroUsize) -> Result<Vec<Record<ReferentialEntry>>, Error> {
        Ok(
            ReferentialEntry::query(ReferentialEntryFilter::default(), None, offset, Some(size))
                .fetch_all(self.executor())
                .await?,
        )
    }
}

impl<C: Connection> ReadOnlyRepository<Expanded<ReferentialEntry>> for C {
    type Filter = ReferentialEntryFilter;

    async fn find(&mut self, filter: ReferentialEntryFilter) -> Result<Vec<Record<Expanded<ReferentialEntry>>>, Error> {
        Ok(Expanded::<ReferentialEntry>::query(filter, None, 0, None)
            .fetch_all(self.executor())
            .await?)
    }

    async fn fetch_by_id(&mut self, id: ReferentialEntryId) -> Result<Record<Expanded<ReferentialEntry>>, Error> {
        Expanded::<ReferentialEntry>::query(ReferentialEntryFilter::default(), Some(&[id]), 0, None)
            .fetch_optional(self.executor())
            .await?
            .ok_or(Error::NotFound)
    }

    async fn fetch_many(
        &mut self,
        ids: &[ReferentialEntryId],
    ) -> Result<Vec<Record<Expanded<ReferentialEntry>>>, Error> {
        Ok(
            Expanded::<ReferentialEntry>::query(ReferentialEntryFilter::default(), Some(ids), 0, None)
                .fetch_all(self.executor())
                .await?,
        )
    }

    async fn count(&mut self) -> Result<usize, Error> {
        self.repository::<ReferentialEntry>().count().await
    }

    async fn fetch_scan(
        &mut self,
        offset: usize,
        size: NonZeroUsize,
    ) -> Result<Vec<Record<Expanded<ReferentialEntry>>>, Error> {
        Ok(
            Expanded::<ReferentialEntry>::query(ReferentialEntryFilter::default(), None, offset, Some(size))
                .fetch_all(self.executor())
                .await?,
        )
    }
}

impl<C: Connection> Repository<ReferentialEntry> for C {
    /// Stores a new entry after its referential's other entries, coded from its name when its referential gives codes
    /// and it has none. Fails with [`Error::NotFound`] when its referential does not exist, [`Error::InvalidValue`]
    /// when it breaks a rule of its referential's shape or its name cannot make a code, and
    /// [`Error::UniqueViolation`] when another entry of its referential has its name or code.
    async fn insert(&mut self, new: &NewReferentialEntry) -> Result<Record<ReferentialEntry>, Error> {
        let mut transaction = self.begin().await?;

        // Locking the referential lets one entry at a time take a code and a position among its entries.
        let referential = transaction.repository::<Referential>().lock(new.referential_id).await?;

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

                Some(Code::abbreviate(&new.name, &taken, referential.kind.abbreviation())?)
            }
            code => code.clone(),
        };

        let entry = ReferentialEntry {
            referential_id: new.referential_id,
            name: new.name.clone(),
            shape: ReferentialEntryShape::new(referential.shape, code, new.shade.clone())?,
        };

        let builtin = match referential.kind {
            ReferentialKind::Builtin(builtin) => Some(builtin),
            ReferentialKind::Custom(_) => None,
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
    async fn update(
        &mut self,
        id: ReferentialEntryId,
        patch: ReferentialEntryPatch,
    ) -> Result<Record<ReferentialEntry>, Error> {
        let mut transaction = self.begin().await?;

        let entry: Record<ReferentialEntry> = sqlx::query_as(
            "SELECT id, referential_id, name, shape, code, shade FROM referential_entries WHERE id = $1 FOR UPDATE",
        )
        .bind(id)
        .fetch_optional(transaction.executor())
        .await?
        .ok_or(Error::NotFound)?;

        let entry = entry.data;

        let entry = ReferentialEntry {
            referential_id: entry.referential_id,
            name: patch.name.unwrap_or(entry.name),
            shape: ReferentialEntryShape::new(
                entry.shape.shape(),
                patch.code.or_else(|| entry.shape.code().cloned()),
                patch.shade.unwrap_or_else(|| entry.shape.shade().cloned()),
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

    /// Deletes the entry for good, without a replacement, as
    /// [`delete_with_removed_file_keys`](Handle::delete_with_removed_file_keys) does.
    async fn delete(&mut self, id: ReferentialEntryId) -> Result<(), Error> {
        self.repository::<ReferentialEntry>()
            .delete_with_removed_file_keys(id, None)
            .await?;

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use sqlx::PgPool;

    use super::*;
    use crate::{
        Database,
        testing::{assert_expanded_repository_contract, assert_repository_contract, name, referential},
    };

    fn code(text: &str) -> Code {
        Code::new(text).unwrap()
    }

    fn shade() -> Shade {
        Shade::new("#6f4e37").unwrap()
    }

    #[test]
    fn an_entry_holds_what_its_referentials_shape_requires() {
        use ReferentialShape::{Code as Coded, Colour, Plain};

        assert_eq!(
            ReferentialEntryShape::new(Plain, None, None),
            Ok(ReferentialEntryShape::Plain)
        );
        assert_eq!(
            ReferentialEntryShape::new(Coded, Some(code("LUM")), None),
            Ok(ReferentialEntryShape::Code(code("LUM")))
        );
        assert_eq!(
            ReferentialEntryShape::new(Colour, Some(code("CA")), Some(shade())),
            Ok(ReferentialEntryShape::Colour {
                code: code("CA"),
                shade: Some(shade())
            })
        );
        assert_eq!(
            ReferentialEntryShape::new(Colour, Some(code("CA")), None).map(|shape| shape.shape()),
            Ok(Colour)
        );
        assert_eq!(
            ReferentialEntryShape::new(Plain, Some(code("BOI")), None),
            Err(ReferentialEntryError::UnexpectedCode)
        );
        assert_eq!(
            ReferentialEntryShape::new(Coded, None, None),
            Err(ReferentialEntryError::MissingCode)
        );
        assert_eq!(
            ReferentialEntryShape::new(Coded, Some(code("LUM")), Some(shade())),
            Err(ReferentialEntryError::UnexpectedShade)
        );
        assert_eq!(
            ReferentialEntryShape::new(Plain, None, Some(shade())),
            Err(ReferentialEntryError::UnexpectedShade)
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

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn follows_the_repository_contract(pool: PgPool) {
        let mut database = Database::from(pool);
        let sizes = database
            .repository::<Referential>()
            .insert(&referential("Size"))
            .await
            .unwrap();
        let entries = [("Small", "SMA"), ("Medium", "MED"), ("Large", "LAR")].map(|(label, abbreviation)| {
            let code = code(abbreviation);

            (
                NewReferentialEntry {
                    referential_id: sizes.id,
                    name: name(label),
                    code: Some(code.clone()),
                    shade: None,
                },
                ReferentialEntry {
                    referential_id: sizes.id,
                    name: name(label),
                    shape: ReferentialEntryShape::Code(code),
                },
            )
        });

        let rows = assert_repository_contract::<ReferentialEntry, _, _>(
            &mut database,
            entries,
            Clone::clone,
            || ReferentialEntryPatch {
                name: Some(name("Regular")),
                ..Default::default()
            },
            |row| row.name = name("Regular"),
            |row| &row.id,
        )
        .await;

        assert_expanded_repository_contract(&mut database, rows).await;
    }
}
