//! The entries of the referentials, such as the collection Lumen or Café of Couleur, and the references fields hold
//! to them.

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
    Connection, Entity, Error, Executor, Expandable, Expanded, Handle, Identity, ReadOnlyRepository, Record,
    Repository, SqlCompat,
    handle::AsRepository,
    models::{Builtin, Referential, ReferentialId, ReferentialKind, ReferentialShape},
    types::{Code, NonBlank, Shade},
};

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

impl Entry {
    /// The query reading the entries, only those of `filter` and of `ids` when set, and at most `size` of them from
    /// the `offset`-th when set, each referential's entries in their order.
    fn query(
        filter: EntryFilter,
        ids: Option<&[EntryId]>,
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

impl Expanded<Entry> {
    /// The query reading the entries as [`Entry::query`] does, each with how many items use it.
    fn query(
        filter: EntryFilter,
        ids: Option<&[EntryId]>,
        offset: usize,
        size: Option<NonZeroUsize>,
    ) -> QueryAs<'_, Postgres, Record<Self>, PgArguments> {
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

impl<C: Connection> Handle<'_, C, Entry, AsRepository> {
    /// The identifier of the entry `entry` refers to, an entry given by name being added to its referential first,
    /// coded, when it has none. Fails as [`Repository::insert`] does.
    pub async fn resolve<R: Builtin>(mut self, entry: &EntryRef<R>) -> Result<EntryId<R>, Error> {
        let name = match entry {
            EntryRef::Id(id) => return Ok(*id),
            EntryRef::Name(name) => name,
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

                let new = NewEntry {
                    referential_id,
                    name: name.clone(),
                    code: None,
                    shade: None,
                };

                EntryId::new(transaction.repository::<Entry>().insert(&new).await?.id.get())
            }
        };

        transaction.commit().await?;

        Ok(id)
    }

    /// The items using the entry `id`; none for an unknown entry.
    pub async fn uses(mut self, id: EntryId) -> Result<Vec<EntryUse>, Error> {
        let uses = sqlx::query_as(
            "SELECT 'material' AS item, id AS item_id, name FROM materials WHERE category_id = $1 \
             UNION ALL SELECT 'filament', id, brand || ' ' || colour FROM filaments WHERE kind_id = $1 \
             ORDER BY item, name",
        )
        .bind(id)
        .fetch_all(self.executor())
        .await?;

        Ok(uses)
    }
}

impl<C: Connection> Handle<'_, C, Expanded<Entry>, AsRepository> {
    /// The entry `id` of the referential `referential_id`. Fails with [`Error::NotFound`] when the referential has no
    /// such entry.
    pub async fn fetch_of(
        mut self,
        referential_id: ReferentialId,
        id: EntryId,
    ) -> Result<Record<Expanded<Entry>>, Error> {
        let filter = EntryFilter {
            referential_id: Some(referential_id),
        };

        Expanded::<Entry>::query(filter, Some(&[id]), 0, None)
            .fetch_optional(self.executor())
            .await?
            .ok_or(Error::NotFound)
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
        Ok(Expanded::<Entry>::query(filter, None, 0, None)
            .fetch_all(self.executor())
            .await?)
    }

    async fn fetch_by_id(&mut self, id: EntryId) -> Result<Record<Expanded<Entry>>, Error> {
        Expanded::<Entry>::query(EntryFilter::default(), Some(&[id]), 0, None)
            .fetch_optional(self.executor())
            .await?
            .ok_or(Error::NotFound)
    }

    async fn fetch_many(&mut self, ids: &[EntryId]) -> Result<Vec<Record<Expanded<Entry>>>, Error> {
        Ok(Expanded::<Entry>::query(EntryFilter::default(), Some(ids), 0, None)
            .fetch_all(self.executor())
            .await?)
    }

    async fn count(&mut self) -> Result<usize, Error> {
        self.repository::<Entry>().count().await
    }

    async fn fetch_scan(&mut self, offset: usize, size: NonZeroUsize) -> Result<Vec<Record<Expanded<Entry>>>, Error> {
        Ok(
            Expanded::<Entry>::query(EntryFilter::default(), None, offset, Some(size))
                .fetch_all(self.executor())
                .await?,
        )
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

                Some(Code::abbreviate(&new.name, &taken, referential.abbreviation())?)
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

        let entry: Record<Entry> = sqlx::query_as(
            "SELECT id, referential_id, name, shape, code, shade FROM referential_entries WHERE id = $1 FOR UPDATE",
        )
        .bind(id)
        .fetch_optional(transaction.executor())
        .await?
        .ok_or(Error::NotFound)?;

        let entry = entry.data;

        let entry = Entry {
            referential_id: entry.referential_id,
            name: patch.name.unwrap_or(entry.name),
            shape: EntryShape::new(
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
