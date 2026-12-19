//! The entries of the referentials, such as the collection Lumen or Café of Couleur, and the references fields hold
//! to them.

use std::{collections::HashSet, marker::PhantomData, num::NonZeroUsize};

use derive_more::Deref;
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
    Child, ChildRepository, Connection, DeletionImpact, Entity, Error, Executor, Expandable, Expanded, Handle,
    Identity, IsolationLevel, Item, ReadOnlyRepository, Record, ReplacementError, Repository, Scoped, SqlCompat,
    Validated,
    handle::AsRepository,
    impact::{IMPACT_ITEMS_SQL, ItemRow},
    models::{Builtin, ProductVariant, Referential, ReferentialId, ReferentialShape},
    replacement::Replacement,
    types::{Code, NonBlank, Shade},
};

/// Why an entry breaks a rule of its referential's shape.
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
    /// Another entry of the same referential, which every item referring to the deleted entry takes instead.
    pub replacement_id: Option<ReferentialEntryId>,
}

/// How many items use an entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, FromRow)]
pub struct ReferentialEntryMetadata {
    #[sqlx(try_from = "i64")]
    pub uses: u64,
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

impl struct_patch::Patch<ReferentialEntryPatch> for ReferentialEntry {
    fn apply(&mut self, patch: ReferentialEntryPatch) {
        if let Some(name) = patch.name {
            self.name = name;
        }

        match &mut self.shape {
            ReferentialEntryShape::Plain => {}
            ReferentialEntryShape::Code(code) => {
                if let Some(new) = patch.code {
                    *code = new;
                }
            }
            ReferentialEntryShape::Colour { code, shade } => {
                if let Some(new) = patch.code {
                    *code = new;
                }

                if let Some(new) = patch.shade {
                    *shade = new;
                }
            }
        }
    }

    fn into_patch(self) -> ReferentialEntryPatch {
        ReferentialEntryPatch {
            name: Some(self.name),
            code: self.shape.code().cloned(),
            shade: self.shape.shade().cloned().map(Some),
        }
    }

    fn into_patch_by_diff(self, previous: Self) -> ReferentialEntryPatch {
        if self == previous {
            Self::new_empty_patch()
        } else {
            self.into_patch()
        }
    }

    fn new_empty_patch() -> ReferentialEntryPatch {
        Default::default()
    }
}

impl Identity for ReferentialEntry {
    type Id = ReferentialEntryId;
}

impl Expandable for ReferentialEntry {
    type Metadata = ReferentialEntryMetadata;
}

impl Entity for ReferentialEntry {
    const TABLE: &'static str = "referential_entries";
    type Context = ();
    type New = (ReferentialId, NewReferentialEntry);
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

                let new = (
                    referential_id,
                    NewReferentialEntry {
                        name: name.clone(),
                        code: None,
                        shade: None,
                    },
                );

                ReferentialEntryId::new(*transaction.repository::<ReferentialEntry>().insert(&new).await?.id)
            }
        };

        transaction.commit().await?;

        Ok(id)
    }
}

impl<C: Connection> Scoped<'_, C, ReferentialEntry> {
    /// Deletes the entry `id` for good, as [`Repository::delete`] does without a replacement and
    /// [`Repository::replace`] with one.
    pub async fn delete_or_replace(
        &mut self,
        id: ReferentialEntryId,
        replacement_id: Option<ReferentialEntryId>,
    ) -> Result<(), Error> {
        let mut transaction = self.connection.begin().await?;

        let referential_id = self.parent;

        sqlx::query_scalar::<_, ReferentialEntryId>(
            "SELECT id FROM referential_entries WHERE id = $1 AND referential_id = $2 FOR UPDATE",
        )
        .bind(id)
        .bind(referential_id)
        .fetch_optional(transaction.executor())
        .await?
        .ok_or(Error::NotFound)?;

        match replacement_id {
            Some(replacement_id) => {
                transaction
                    .repository::<ReferentialEntry>()
                    .move_uses(referential_id, id, replacement_id)
                    .await?;
            }
            None => {
                let products: Vec<ItemRow> = sqlx::query_as(AssertSqlSafe(format!(
                    "WITH {IMPACT_ITEMS_SQL} SELECT items.* FROM impact_items AS items JOIN products \
                     ON items.kind = 'product' AND items.id = products.id \
                     WHERE $1 IN (products.category_id, products.collection_id) ORDER BY label, id",
                )))
                .bind(id)
                .fetch_all(transaction.executor())
                .await?;

                if !products.is_empty() {
                    return Err(ReplacementError::Required(products.into_iter().map(Item::from).collect()).into());
                }

                transaction.repository::<ProductVariant>().delete_taking(&[id]).await?
            }
        };

        sqlx::query("DELETE FROM referential_entries WHERE id = $1 AND referential_id = $2")
            .bind(id)
            .bind(referential_id)
            .execute(transaction.executor())
            .await?;

        transaction.commit().await?;

        Ok(())
    }
}

impl<C: Connection> Handle<'_, C, ReferentialEntry, AsRepository> {
    /// Gives every item referring to the entry `id` of the referential `referential_id` the entry `replacement_id`
    /// instead; an option picking both keeps the replacement once. Fails with [`ReplacementError::Unknown`](crate::ReplacementError::Unknown) when the
    /// replacement is not another entry of the referential, and with [`ReplacementError::Duplicates`](crate::ReplacementError::Duplicates) naming the
    /// products, filaments and variants that would then be alike another one of theirs.
    async fn move_uses(
        mut self,
        referential_id: ReferentialId,
        id: ReferentialEntryId,
        replacement_id: ReferentialEntryId,
    ) -> Result<(), Error> {
        let mut entries = self.repository::<ReferentialEntry>().of(referential_id);
        let found = entries.fetch_by_id(replacement_id);
        let replacement = Replacement::check(id, replacement_id, found).await?;

        // Products and filaments are told apart by their other fields, variants by the values they take.
        replacement
            .refuse_duplicates(
                self.executor(),
                AssertSqlSafe(format!(
                    "WITH {IMPACT_ITEMS_SQL} , variant_values AS ( \
                         SELECT variants.id, variants.product_version_id, bool_or(entry_id = $1) AS takes_entry, \
                         array_agg(option_id ORDER BY option_id) AS options, \
                         array_agg(CASE entry_id WHEN $1 THEN $2 ELSE entry_id END ORDER BY option_id) AS entries \
                         FROM product_variants AS variants \
                         JOIN product_variant_values AS variant_values ON variant_values.variant_id = variants.id \
                         GROUP BY variants.id \
                     ) \
                     SELECT items.* FROM impact_items AS items JOIN products AS moved \
                     ON items.kind = 'product' AND items.id = moved.id \
                     WHERE $1 IN (moved.category_id, moved.collection_id) AND EXISTS ( \
                         SELECT FROM products AS kept WHERE kept.name IS NOT DISTINCT FROM moved.name \
                         AND kept.category_id = CASE moved.category_id WHEN $1 THEN $2 ELSE moved.category_id END \
                         AND kept.collection_id = \
                         CASE moved.collection_id WHEN $1 THEN $2 ELSE moved.collection_id END \
                     ) \
                     UNION ALL SELECT items.* FROM impact_items AS items JOIN filaments AS moved \
                     ON items.kind = 'filament' AND items.id = moved.id \
                     WHERE moved.kind_id = $1 AND EXISTS ( \
                         SELECT FROM filaments AS kept \
                         WHERE kept.kind_id = $2 AND kept.brand = moved.brand AND kept.colour = moved.colour \
                     ) \
                     UNION ALL SELECT items.* FROM impact_items AS items JOIN variant_values AS moved \
                     ON items.kind = 'product_variant' AND items.id = moved.id \
                     WHERE moved.takes_entry AND EXISTS ( \
                         SELECT FROM variant_values AS kept WHERE kept.product_version_id = moved.product_version_id \
                         AND kept.id <> moved.id AND kept.options = moved.options AND kept.entries = moved.entries \
                     ) \
                     ORDER BY kind, label, id",
                )),
            )
            .await?;

        for query in [
            "UPDATE materials SET category_id = $2 WHERE category_id = $1",
            "UPDATE filaments SET kind_id = $2 WHERE kind_id = $1",
            "UPDATE products SET category_id = $2 WHERE category_id = $1",
            "UPDATE products SET collection_id = $2 WHERE collection_id = $1",
            "UPDATE product_version_files SET file_type_id = $2 WHERE file_type_id = $1",
            "INSERT INTO product_version_option_values (option_id, entry_id) \
             SELECT option_id, $2 FROM product_version_option_values WHERE entry_id = $1 ON CONFLICT DO NOTHING",
            "UPDATE product_variant_values SET entry_id = $2 WHERE entry_id = $1",
        ] {
            sqlx::query(query)
                .bind(id)
                .bind(replacement_id)
                .execute(self.executor())
                .await?;
        }

        Ok(())
    }
}

impl Child for ReferentialEntry {
    type Parent = ReferentialId;
}

impl<C: Connection> ChildRepository<ReferentialEntry> for Scoped<'_, C, ReferentialEntry> {
    type New = NewReferentialEntry;

    async fn find(&mut self) -> Result<Vec<Record<ReferentialEntry>>, Error> {
        self.connection
            .repository::<ReferentialEntry>()
            .find(ReferentialEntryFilter::from_referential(self.parent))
            .await
    }

    async fn fetch_by_id(&mut self, id: ReferentialEntryId) -> Result<Record<ReferentialEntry>, Error> {
        ReferentialEntry::query(
            ReferentialEntryFilter::from_referential(self.parent),
            Some(&[id]),
            0,
            None,
        )
        .fetch_optional(self.connection.executor())
        .await?
        .ok_or(Error::NotFound)
    }

    async fn delete(&mut self, id: ReferentialEntryId) -> Result<(), Error> {
        self.delete_or_replace(id, None).await?;

        Ok(())
    }

    async fn replace(&mut self, id: ReferentialEntryId, replacement_id: ReferentialEntryId) -> Result<(), Error> {
        self.delete_or_replace(id, Some(replacement_id)).await?;

        Ok(())
    }

    /// Stores a new entry after its referential's other entries, coded from its name when its referential gives codes
    /// and it has none. Fails with [`Error::NotFound`] when its referential does not exist, [`Error::InvalidValue`]
    /// when it breaks a rule of its referential's shape or its name cannot make a code, and
    /// [`Error::UniqueViolation`] when another entry of its referential has its name or code.
    async fn insert(&mut self, new: &NewReferentialEntry) -> Result<Record<ReferentialEntry>, Error> {
        let referential_id = self.parent;
        let mut transaction = self.connection.begin().await?;

        // Locking the referential lets one entry at a time take a code and a position among its entries.
        let referential = transaction.repository::<Referential>().lock(referential_id).await?;

        let code = match &new.code {
            None if referential.shape != ReferentialShape::Plain => {
                let taken: HashSet<Code> = sqlx::query_scalar(
                    "SELECT code FROM referential_entries WHERE referential_id = $1 AND code IS NOT NULL",
                )
                .bind(referential_id)
                .fetch_all(transaction.executor())
                .await?
                .into_iter()
                .collect();

                Some(Code::abbreviate(&new.name, &taken, referential.kind.abbreviation())?)
            }
            code => code.clone(),
        };

        let entry = ReferentialEntry {
            referential_id,
            name: new.name.clone(),
            shape: ReferentialEntryShape::new(referential.shape, code, new.shade.clone())?,
        }
        .validate(&())?
        .into_inner();

        let id = sqlx::query_scalar(
            "INSERT INTO referential_entries (referential_id, shape, builtin, position, name, code, shade) \
             SELECT id, shape, builtin, \
             (SELECT coalesce(max(position), 0) + 1 FROM referential_entries WHERE referential_id = $1), $2, $3, $4 \
             FROM referentials WHERE id = $1 RETURNING id",
        )
        .bind(entry.referential_id)
        .bind(&entry.name)
        .bind(entry.shape.code())
        .bind(entry.shape.shade())
        .fetch_optional(transaction.executor())
        .await?
        .ok_or(Error::NotFound)?;

        transaction.commit().await?;

        Ok(Record { id, data: entry })
    }

    /// Changes the fields of the entry `id` that `patch` holds and keeps the others. Fails with [`Error::NotFound`]
    /// when it does not exist, [`Error::InvalidValue`] when it would break a rule of its referential's shape, and
    /// [`Error::UniqueViolation`] when another entry of its referential has its name or code.
    async fn patch(
        &mut self,
        id: ReferentialEntryId,
        patch: ReferentialEntryPatch,
    ) -> Result<Record<ReferentialEntry>, Error> {
        let mut transaction = self.connection.begin().await?;

        let stored = transaction.repository::<ReferentialEntry>().lock(id).await?;

        if stored.referential_id != self.parent {
            return Err(Error::NotFound);
        }

        let record = transaction.repository::<ReferentialEntry>().patch(id, patch).await?;

        transaction.commit().await?;

        Ok(record)
    }

    /// What deleting the entry `id` of the referential `referential_id` touches, as [`Repository::deletion_impact`]
    /// lists it. Fails with [`Error::NotFound`] when the referential has no such entry.
    async fn deletion_impact(&mut self, id: ReferentialEntryId) -> Result<Vec<DeletionImpact>, Error> {
        let rows = sqlx::query(AssertSqlSafe(format!(
            "WITH {IMPACT_ITEMS_SQL} SELECT impacts.* FROM referential_entries AS entry \
             LEFT JOIN LATERAL ( SELECT items.*, 'replacement_required' AS effect, \
             CASE products.category_id WHEN entry.id THEN 'category_id' ELSE 'collection_id' END AS field \
             FROM impact_items AS items JOIN products ON items.kind = 'product' AND items.id = products.id \
             WHERE entry.id IN (products.category_id, products.collection_id) \
             UNION ALL SELECT items.*, 'cleared', 'category_id' FROM impact_items AS items \
             JOIN materials ON items.kind = 'material' AND items.id = materials.id WHERE materials.category_id = entry.id \
             UNION ALL SELECT items.*, 'cleared', 'kind_id' FROM impact_items AS items \
             JOIN filaments ON items.kind = 'filament' AND items.id = filaments.id WHERE filaments.kind_id = entry.id \
             UNION ALL SELECT items.*, 'cleared', 'file_type_id' FROM impact_items AS items \
             JOIN product_version_files AS version_files \
             ON items.kind = 'product_version_file' AND items.id = version_files.file_id \
             WHERE version_files.file_type_id = entry.id \
             UNION ALL SELECT items.*, 'cleared', 'value_ids' FROM impact_items AS items \
             JOIN product_version_option_values AS option_values \
             ON items.kind = 'product_version_option' AND items.id = option_values.option_id \
             WHERE option_values.entry_id = entry.id \
             UNION ALL SELECT items.*, 'deleted', 'value_id' FROM impact_items AS items \
             WHERE items.kind = 'product_variant' AND EXISTS ( \
                 SELECT FROM product_variant_values WHERE variant_id = items.id AND entry_id = entry.id \
             ) \
             ) AS impacts ON true WHERE entry.id = $1 AND entry.referential_id = $2 \
             ORDER BY impacts.kind, impacts.label, impacts.id",
        )))
        .bind(id)
        .bind(self.parent)
        .fetch_all(self.connection.executor()).await?;

        DeletionImpact::from_child_rows(rows)
    }
}

impl<C: Connection> Scoped<'_, C, Expanded<ReferentialEntry>> {
    /// The entries of this referential, each with how many items use it.
    pub async fn find(&mut self) -> Result<Vec<Record<Expanded<ReferentialEntry>>>, Error> {
        self.connection
            .repository::<Expanded<ReferentialEntry>>()
            .find(ReferentialEntryFilter::from_referential(self.parent))
            .await
    }

    /// The entry `id` of the referential `referential_id`. Fails with [`Error::NotFound`] when the referential has no
    /// such entry.
    pub async fn fetch_by_id(&mut self, id: ReferentialEntryId) -> Result<Record<Expanded<ReferentialEntry>>, Error> {
        Expanded::<ReferentialEntry>::query(
            ReferentialEntryFilter::from_referential(self.parent),
            Some(&[id]),
            0,
            None,
        )
        .fetch_optional(self.connection.executor())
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
    async fn insert(
        &mut self,
        (parent, new): &(ReferentialId, NewReferentialEntry),
    ) -> Result<Record<ReferentialEntry>, Error> {
        self.repository::<ReferentialEntry>().of(*parent).insert(new).await
    }

    async fn update(
        &mut self,
        id: ReferentialEntryId,
        row: Validated<ReferentialEntry>,
    ) -> Result<Record<ReferentialEntry>, Error> {
        sqlx::query_as("UPDATE referential_entries SET name = $2, code = $3, shade = $4 WHERE id = $1 RETURNING *")
            .bind(id)
            .bind(&row.name)
            .bind(row.shape.code())
            .bind(row.shape.shade())
            .fetch_optional(self.executor())
            .await?
            .ok_or(Error::NotFound)
    }

    /// Deletes the entry for good, with the variants taking it as a value; the materials, filaments and version files
    /// using it lose their category, kind or file type, and the options picking it lose that value. Fails with
    /// [`ReplacementError::Required`] naming the products taking it as their category or collection:
    /// [`Repository::replace`] deletes it.
    async fn delete(&mut self, id: ReferentialEntryId) -> Result<(), Error> {
        let parent = self
            .repository::<ReferentialEntry>()
            .fetch_by_id(id)
            .await?
            .referential_id;
        self.repository::<ReferentialEntry>()
            .of(parent)
            .delete_or_replace(id, None)
            .await?;

        Ok(())
    }

    /// The products taking it as their category or collection, naming `category_id` or `collection_id`, which need
    /// a replacement; the materials, filaments and version files it is cleared from, naming
    /// `category_id`, `kind_id` or `file_type_id`; the options picking it, cleared of it in `value_ids`; and the
    /// variants taking it, naming `value_id`.
    async fn deletion_impact(&mut self, id: ReferentialEntryId) -> Result<Vec<DeletionImpact>, Error> {
        let mut transaction = self.begin_with(IsolationLevel::RepeatableRead).await?;
        let referential_id = transaction
            .repository::<ReferentialEntry>()
            .fetch_by_id(id)
            .await?
            .referential_id;

        let impact = transaction
            .repository::<ReferentialEntry>()
            .of(referential_id)
            .deletion_impact(id)
            .await?;

        transaction.commit().await?;

        Ok(impact)
    }

    /// Gives the items referring to it the replacement, another entry of its referential, then deletes it; an option
    /// picking both keeps the replacement once. Fails with [`ReplacementError::Duplicates`](crate::ReplacementError::Duplicates) naming the products,
    /// filaments and variants that would then be alike another one of theirs.
    async fn replace(&mut self, id: ReferentialEntryId, replacement_id: ReferentialEntryId) -> Result<(), Error> {
        let parent = self
            .repository::<ReferentialEntry>()
            .fetch_by_id(id)
            .await?
            .referential_id;
        self.repository::<ReferentialEntry>()
            .of(parent)
            .delete_or_replace(id, Some(replacement_id))
            .await?;

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use sqlx::PgPool;

    use super::*;
    use crate::{
        Database, Effect, Item, ItemKind, Parent, ReferenceField, ReplacementError,
        models::ProductVersionOption,
        testing::{
            assert_deletion_impact_contract, assert_expanded_repository_contract, assert_replacement_contract,
            assert_repository_contract, cleared, name, referential, store_catalogue, store_colours, touched,
        },
    };

    fn code(text: &str) -> Code {
        Code::new(text).unwrap()
    }

    fn shade() -> Shade {
        Shade::new("#6f4e37").unwrap()
    }

    /// Stores the term `label` of the built-in referential `builtin`, coded `code`.
    async fn store_term(database: &mut Database, builtin: &str, label: &str, code: Option<&str>) -> ReferentialEntryId {
        sqlx::query_scalar(
            "INSERT INTO referential_entries (referential_id, shape, builtin, position, name, code) \
             SELECT id, shape, builtin, 100, $2, $3 FROM referentials WHERE builtin = $1::builtin_referential \
             RETURNING id",
        )
        .bind(builtin)
        .bind(label)
        .bind(code)
        .fetch_one(database.executor())
        .await
        .unwrap()
    }

    /// The collection of the product `product_id`.
    async fn collection_of(database: &mut Database, product_id: i64) -> ReferentialEntryId {
        sqlx::query_scalar("SELECT collection_id FROM products WHERE id = $1")
            .bind(product_id)
            .fetch_one(database.executor())
            .await
            .unwrap()
    }

    /// The duplicates a refused replacement names.
    fn duplicates(error: Error) -> Vec<Item> {
        let Error::Replacement(ReplacementError::Duplicates(items)) = error else {
            panic!("{error:?}")
        };

        items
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
            matches!(Error::from(foreign_category.unwrap_err()), Error::ForeignKeyViolation),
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
                (
                    sizes.id,
                    NewReferentialEntry {
                        name: name(label),
                        code: Some(code.clone()),
                        shade: None,
                    },
                ),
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

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn deleting_a_term_clears_it_from_other_items_and_requires_a_replacement_for_products(pool: PgPool) {
        let mut database = Database::from(pool);
        let catalogue = store_catalogue(&mut database).await;
        let unused = store_term(&mut database, "collection", "Lumen", Some("LUM")).await;
        let notice = store_term(&mut database, "file_type", "Notice", None).await;
        let electrique = store_term(&mut database, "material_category", "Électrique", None).await;
        let pla: ReferentialEntryId = sqlx::query_scalar("SELECT kind_id FROM filaments WHERE id = 1")
            .fetch_one(database.executor())
            .await
            .unwrap();
        let version_parents = [
            (ItemKind::Product, catalogue.product),
            (ItemKind::ProductVersion, catalogue.product_version),
        ];

        let file_id: i64 = sqlx::query_scalar(
            "WITH file AS ( \
                 INSERT INTO files (name, size, added_at, storage_key) VALUES ('notice.pdf', 1, now(), 'notice') \
                 RETURNING id \
             ) \
             INSERT INTO product_version_files (file_id, product_version_id, file_type_id) \
             SELECT id, $1, $2 FROM file RETURNING file_id",
        )
        .bind(catalogue.product_version)
        .bind(notice)
        .fetch_one(database.executor())
        .await
        .unwrap();

        sqlx::query("UPDATE materials SET category_id = $1 WHERE id = 1")
            .bind(electrique)
            .execute(database.executor())
            .await
            .unwrap();

        assert_deletion_impact_contract::<ReferentialEntry>(
            &mut database,
            Some(unused),
            notice,
            &[cleared(
                ItemKind::ProductVersionFile,
                file_id,
                "notice.pdf",
                &version_parents,
                ReferenceField::FileTypeId,
            )],
        )
        .await;
        assert_deletion_impact_contract::<ReferentialEntry>(
            &mut database,
            None,
            electrique,
            &[cleared(
                ItemKind::Material,
                1,
                "Câble textile",
                &[],
                ReferenceField::CategoryId,
            )],
        )
        .await;
        assert_deletion_impact_contract::<ReferentialEntry>(
            &mut database,
            None,
            pla,
            &[
                cleared(ItemKind::Filament, 2, "Elegoo PLA Pearl", &[], ReferenceField::KindId),
                cleared(
                    ItemKind::Filament,
                    1,
                    "Polymaker PLA Silver",
                    &[],
                    ReferenceField::KindId,
                ),
            ],
        )
        .await;

        let cleared_fields: (Option<i64>, Option<i64>, Option<i64>) = sqlx::query_as(
            "SELECT (SELECT file_type_id FROM product_version_files WHERE file_id = $1), \
             (SELECT category_id FROM materials WHERE id = 1), (SELECT kind_id FROM filaments WHERE id = 1)",
        )
        .bind(file_id)
        .fetch_one(database.executor())
        .await
        .unwrap();

        assert_eq!(cleared_fields, (None, None, None));

        let ondra = collection_of(&mut database, catalogue.product).await;

        assert_deletion_impact_contract::<ReferentialEntry>(
            &mut database,
            None,
            ondra,
            &[DeletionImpact {
                effect: Effect::ReplacementRequired,
                ..touched(
                    ItemKind::Product,
                    catalogue.product,
                    "Lamp Ondra Desk",
                    &[],
                    Some(ReferenceField::CollectionId),
                )
            }],
        )
        .await;
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn a_replacement_takes_a_term_s_place_unless_it_makes_two_items_alike(pool: PgPool) {
        let mut database = Database::from(pool);
        let catalogue = store_catalogue(&mut database).await;
        let ondra = collection_of(&mut database, catalogue.product).await;
        let lumen = store_term(&mut database, "collection", "Lumen", Some("LUM")).await;
        let mira = store_term(&mut database, "collection", "Mira", Some("MIR")).await;
        let petg = store_term(&mut database, "filament_kind", "PETG+", None).await;

        sqlx::query(
            "INSERT INTO products (category_id, collection_id, name) \
             SELECT category_id, $2, name FROM products WHERE id = $1",
        )
        .bind(catalogue.product)
        .bind(lumen)
        .execute(database.executor())
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO filaments (brand, kind_id, colour, shade) VALUES ('Polymaker', $1, 'Silver', '#cccccc')",
        )
        .bind(petg)
        .execute(database.executor())
        .await
        .unwrap();

        let pla: ReferentialEntryId = sqlx::query_scalar("SELECT kind_id FROM filaments WHERE id = 1")
            .fetch_one(database.executor())
            .await
            .unwrap();

        for (id, replacement_id, expected) in [
            (ondra, lumen, (ItemKind::Product, catalogue.product, "Lamp Ondra Desk")),
            (petg, pla, (ItemKind::Filament, 3, "Polymaker PETG+ Silver")),
        ] {
            let error = database
                .repository::<ReferentialEntry>()
                .replace(id, replacement_id)
                .await
                .unwrap_err();

            assert_eq!(
                duplicates(error),
                [Item {
                    kind: expected.0,
                    id: expected.1,
                    label: expected.2.to_owned(),
                    parents: Vec::new(),
                }]
            );
        }

        assert_replacement_contract::<ReferentialEntry>(&mut database, ondra, mira, ReferentialEntryId::new(999)).await;
        assert_eq!(collection_of(&mut database, catalogue.product).await, mira);

        let error = database
            .repository::<ReferentialEntry>()
            .replace(mira, pla)
            .await
            .unwrap_err();

        assert!(
            matches!(&error, Error::Replacement(ReplacementError::Unknown)),
            "a term of another vocabulary cannot replace it: {error:?}"
        );
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn deleting_an_attribute_value_deletes_its_variants_and_clears_it_from_options(pool: PgPool) {
        let mut database = Database::from(pool);
        let colours = store_colours(&mut database).await;
        let [cafe, ble, noir, lin] = colours.values;
        let version_parents = [
            (ItemKind::Product, colours.product),
            (ItemKind::ProductVersion, colours.product_version),
        ];

        assert_deletion_impact_contract::<ReferentialEntry>(
            &mut database,
            Some(lin),
            cafe,
            &[
                touched(
                    ItemKind::ProductVariant,
                    colours.variants[0],
                    "FLOOR-CA",
                    &version_parents,
                    Some(ReferenceField::ValueId),
                ),
                cleared(
                    ItemKind::ProductVersionOption,
                    colours.option,
                    "Lamp Ondra Floor v1 · Couleur",
                    &version_parents,
                    ReferenceField::ValueIds,
                ),
            ],
        )
        .await;

        let option = database
            .repository::<ProductVersionOption>()
            .fetch_by_id(crate::models::ProductVersionOptionId(colours.option))
            .await
            .unwrap();

        assert_eq!(option.data.value_ids, [ble, noir], "the option keeps its other values");
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn a_replacement_takes_an_attribute_value_s_place_unless_it_makes_two_variants_alike(pool: PgPool) {
        let mut database = Database::from(pool);
        let colours = store_colours(&mut database).await;
        let [cafe, ble, noir, _] = colours.values;

        let error = database
            .repository::<ReferentialEntry>()
            .replace(cafe, ble)
            .await
            .unwrap_err();

        assert_eq!(
            duplicates(error),
            [Item {
                kind: ItemKind::ProductVariant,
                id: colours.variants[0],
                label: "FLOOR-CA".to_owned(),
                parents: vec![
                    Parent {
                        kind: ItemKind::Product,
                        id: colours.product,
                    },
                    Parent {
                        kind: ItemKind::ProductVersion,
                        id: colours.product_version,
                    },
                ],
            }],
            "FLOOR-CA would take Blé like FLOOR-BL"
        );

        assert_replacement_contract::<ReferentialEntry>(&mut database, cafe, noir, ReferentialEntryId::new(999)).await;

        let option = database
            .repository::<ProductVersionOption>()
            .fetch_by_id(crate::models::ProductVersionOptionId(colours.option))
            .await
            .unwrap();
        let variant = database
            .repository::<ProductVariant>()
            .fetch_by_id(crate::models::ProductVariantId(colours.variants[0]))
            .await
            .unwrap();

        assert_eq!(
            option.data.value_ids,
            [ble, noir],
            "the option picks the replacement once"
        );
        assert_eq!(variant.data.values[0].value_id, noir);
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn a_replacement_ignores_a_variant_taking_an_option_the_moved_one_predates(pool: PgPool) {
        let mut database = Database::from(pool);
        let colours = store_colours(&mut database).await;
        let [cafe, ble, ..] = colours.values;

        let taille = database
            .repository::<Referential>()
            .insert(&referential("Taille"))
            .await
            .unwrap();
        let small = database
            .repository::<ReferentialEntry>()
            .insert(&(
                taille.id,
                NewReferentialEntry {
                    name: name("S"),
                    code: None,
                    shade: None,
                },
            ))
            .await
            .unwrap();

        sqlx::query(
            "WITH option AS (INSERT INTO product_version_options (product_version_id, referential_id) \
                 VALUES ($1, $2) RETURNING id), \
             option_value AS (INSERT INTO product_version_option_values (option_id, entry_id) \
                 SELECT id, $3 FROM option) \
             INSERT INTO product_variant_values (variant_id, option_id, entry_id) SELECT $4, id, $3 FROM option",
        )
        .bind(colours.product_version)
        .bind(taille.id)
        .bind(small.id)
        .bind(colours.variants[1])
        .execute(database.executor())
        .await
        .unwrap();

        database
            .repository::<ReferentialEntry>()
            .replace(cafe, ble)
            .await
            .unwrap();
    }
}
