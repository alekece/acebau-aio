//! The variants of product versions, each a combination of the version's options with its SKU, and their PostgreSQL
//! storage.

use std::{collections::HashMap, num::NonZeroUsize};

use acebau_unit::{Length, Mass, Price};
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use sqlx::{
    FromRow, Postgres, Row,
    postgres::{PgArguments, PgRow},
    query::QueryAs,
};
use struct_patch::Patch;
use thiserror::Error;

use crate::{
    ChildOf, Connection, CopyFrom, Entity, Error, Executor, Handle, Identity, ReadOnlyRepository, Record, Repository,
    SqlCompat, Transaction, UniqueViolationKind, Validated,
    handle::AsRepository,
    models::{
        FileField, FileId, ProductId, ProductVersion, ProductVersionId, ProductVersionOption,
        ProductVersionOptionFilter, ProductVersionOptionId, ProductVersionOptionsExt, RecipeLine, ReferentialEntryId,
    },
    repository::Update,
    types::{NonNegative, Positive, Sku},
};

/// Why a variant of a product version breaks a rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum ProductVariantError {
    /// A variant takes one value of each option of its version that uses values, among those the option uses.
    #[error("a variant takes one of the values of each option of its version")]
    InvalidValues,
    /// A variant's values make no SKU: an option of its version lacks its value, or the SKU pattern makes a blank
    /// one.
    #[error("the variant's values make no SKU")]
    NoSku,
}

/// The identifier of a variant of a product version.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, sqlx::Type)]
#[sqlx(transparent)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(transparent))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct ProductVariantId(pub i64);

/// The value a variant takes for an option of its version.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct ProductVariantValue {
    pub option_id: ProductVersionOptionId,
    /// One of the values the option uses, an entry of its attribute; renaming the entry renames it.
    pub value_id: ReferentialEntryId,
}

/// A variant of a product version: one combination of the version's options, with its SKU.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
#[derive(Patch)]
#[patch(attribute(derive(Debug, Default, Clone, PartialEq, Eq)))]
#[patch(attribute(cfg_attr(feature = "serde", derive(Deserialize))))]
#[patch(attribute(cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))))]
#[patch(attribute(
    doc = "The fields of a variant to change; a field left out keeps its value, and `null` removes the photo or clears"
))]
#[patch(attribute(doc = "the price or a packed dimension. Its SKU is kept unless the server regenerates it."))]
pub struct ProductVariant {
    /// The version it is a variant of; it never changes.
    #[patch(skip)]
    pub product_version_id: ProductVersionId,
    /// Its values, one per option of its version, in the order of the options. An option has none when it was given
    /// values after the variant; deleting a value deletes the variants taking it.
    #[patch(attribute(cfg_attr(
        feature = "serde",
        serde(default, deserialize_with = "::serde_with::rust::unwrap_or_skip::deserialize")
    )))]
    #[patch(attribute(cfg_attr(feature = "utoipa", schema(nullable = false))))]
    #[patch(attribute(doc = "All its values, as [`NewProductVariant::values`] gives them."))]
    pub values: Vec<ProductVariantValue>,
    /// Its SKU, unique within its version: made at creation from the settings' SKU pattern and the codes of its
    /// product and its values, and kept when they change.
    #[patch(attribute(cfg_attr(feature = "serde", serde(skip))))]
    #[patch(attribute(doc = "Its new SKU, which only the server sets, when it regenerates it."))]
    pub sku: Sku,
    /// Its photo, when it has one.
    #[patch(attribute(cfg_attr(feature = "serde", serde(default, with = "::serde_with::rust::double_option"))))]
    #[patch(attribute(cfg_attr(feature = "utoipa", schema(nullable = true))))]
    pub photo_file_id: Option<FileId>,
    /// Its price excluding VAT.
    #[patch(attribute(cfg_attr(feature = "serde", serde(default, with = "::serde_with::rust::double_option"))))]
    #[patch(attribute(cfg_attr(feature = "utoipa", schema(nullable = true))))]
    pub price: Option<NonNegative<Price>>,
    /// Its length once packed.
    #[patch(attribute(cfg_attr(feature = "serde", serde(default, with = "::serde_with::rust::double_option"))))]
    #[patch(attribute(cfg_attr(feature = "utoipa", schema(nullable = true))))]
    pub length: Option<Positive<Length>>,
    /// Its width once packed.
    #[patch(attribute(cfg_attr(feature = "serde", serde(default, with = "::serde_with::rust::double_option"))))]
    #[patch(attribute(cfg_attr(feature = "utoipa", schema(nullable = true))))]
    pub width: Option<Positive<Length>>,
    /// Its height once packed.
    #[patch(attribute(cfg_attr(feature = "serde", serde(default, with = "::serde_with::rust::double_option"))))]
    #[patch(attribute(cfg_attr(feature = "utoipa", schema(nullable = true))))]
    pub height: Option<Positive<Length>>,
    /// Its weight once packed.
    #[patch(attribute(cfg_attr(feature = "serde", serde(default, with = "::serde_with::rust::double_option"))))]
    #[patch(attribute(cfg_attr(feature = "utoipa", schema(nullable = true))))]
    pub weight: Option<Positive<Mass>>,
    /// Whether it is archived: withdrawn from sale, keeping its SKU and values, until it is restored.
    #[patch(attribute(cfg_attr(
        feature = "serde",
        serde(default, deserialize_with = "::serde_with::rust::unwrap_or_skip::deserialize")
    )))]
    #[patch(attribute(cfg_attr(feature = "utoipa", schema(nullable = false))))]
    #[patch(attribute(doc = "`true` archives the variant, `false` restores it."))]
    pub archived: bool,
}

/// A variant to add to a product version, which gets the SKU its values make.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Deserialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct NewProductVariant {
    /// Its values: one of each option of its version that uses values, among those the option uses.
    pub values: Vec<ProductVariantValue>,
    /// Its photo, a file received beforehand.
    #[cfg_attr(feature = "serde", serde(default))]
    pub photo_file_id: Option<FileId>,
    /// Its price excluding VAT.
    #[cfg_attr(feature = "serde", serde(default))]
    pub price: Option<NonNegative<Price>>,
    #[cfg_attr(feature = "serde", serde(default))]
    pub length: Option<Positive<Length>>,
    #[cfg_attr(feature = "serde", serde(default))]
    pub width: Option<Positive<Length>>,
    #[cfg_attr(feature = "serde", serde(default))]
    pub height: Option<Positive<Length>>,
    #[cfg_attr(feature = "serde", serde(default))]
    pub weight: Option<Positive<Mass>>,
    /// A variant whose recipe it starts from, as copies of its lines; without it, its recipe starts empty.
    #[cfg_attr(feature = "serde", serde(default))]
    pub copy_recipe_from: Option<ProductVariantId>,
    /// Its SKU, which only the server sets.
    #[cfg_attr(feature = "serde", serde(skip))]
    pub sku: Option<Sku>,
}

/// A copy of a variant to add to its version, with values of its own, which gets the SKU they make.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Deserialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct ProductVariantCopy {
    /// Its values, as [`NewProductVariant::values`] gives them.
    pub values: Vec<ProductVariantValue>,
    /// Its price excluding VAT. Omit to keep the source's price, or give `null` to leave the copy unpriced.
    #[cfg_attr(feature = "serde", serde(default, with = "::serde_with::rust::double_option"))]
    #[cfg_attr(feature = "utoipa", schema(nullable = true))]
    pub price: Option<Option<NonNegative<Price>>>,
    /// Whether it links the same photo and takes its source's packed dimensions and weight; `true` by default.
    #[cfg_attr(feature = "serde", serde(default = "crate::serde::boolean_true"))]
    pub copy_characteristics: bool,
    /// Whether it takes copies of its source's recipe lines; `true` by default.
    #[cfg_attr(feature = "serde", serde(default = "crate::serde::boolean_true"))]
    pub copy_recipe: bool,
    /// Its SKU, which only the server sets.
    #[cfg_attr(feature = "serde", serde(skip))]
    pub sku: Option<Sku>,
}

/// A preview of the SKU some values make for a variant of a version, from a pattern, and of whether the variant could
/// have it; nothing is stored. `ValuesTaken` means adding a variant with these values would fail, because another
/// variant of the version has them.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(
    feature = "serde",
    derive(Serialize),
    serde(tag = "status", rename_all = "snake_case")
)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub enum SkuPreview {
    /// They make this SKU, which no other variant of the version has: adding the variant or regenerating its SKU
    /// gives it.
    Free { sku: Sku },
    /// They make a SKU another variant of the version has: adding the variant gives this one, the SKU they make
    /// followed by the smallest number from 2 that keeps it unique, and regenerating its SKU fails.
    Numbered { sku: Sku },
    /// They make this SKU, but another variant of the version takes these values: adding the variant fails.
    ValuesTaken { sku: Sku },
    /// They make none: an option of the version lacks its value, or the pattern makes a blank SKU.
    None,
}

/// Which variants of product versions to find: every one, or only those of a version, taking a value of an option,
/// taking one or more values, taking a value other than some, or several of these.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Deserialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::IntoParams), into_params(parameter_in = Query))]
pub struct ProductVariantFilter {
    /// Only variants of current versions.
    #[cfg_attr(feature = "serde", serde(skip))]
    pub current: bool,
    /// Only the variants of the version with this identifier.
    #[cfg_attr(feature = "serde", serde(skip))]
    pub product_version: Option<ProductVersionId>,
    /// Only the variants taking a value of the option with this identifier.
    pub option: Option<ProductVersionOptionId>,
    /// Only the variants taking the value with this identifier.
    pub value: Option<ReferentialEntryId>,
    /// Only the variants taking one of these values.
    #[cfg_attr(feature = "serde", serde(skip))]
    pub values: Option<Vec<ReferentialEntryId>>,
    /// Only the variants taking a value other than these.
    #[cfg_attr(feature = "serde", serde(skip))]
    pub excluded_values: Option<Vec<ReferentialEntryId>>,
}

/// What a variant's values are checked against: the values it has, none for a new variant, the options of its
/// version, and the values its version's other variants take.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct ProductVariantContext {
    pub current_values: Option<Vec<ProductVariantValue>>,
    pub options: Vec<Record<ProductVersionOption>>,
    pub taken_values: Vec<Vec<ProductVariantValue>>,
}

impl ProductVariantFilter {
    /// The variants of the version `product_version_id`.
    pub fn from_product_version(product_version_id: ProductVersionId) -> Self {
        Self::default().with_product_version(product_version_id)
    }

    /// The variants taking a value of the option `option_id`.
    pub fn from_option(option_id: ProductVersionOptionId) -> Self {
        Self {
            option: Some(option_id),
            ..Self::default()
        }
    }

    /// The variants taking one of the values `values`.
    pub fn taking(values: impl Into<Vec<ReferentialEntryId>>) -> Self {
        Self {
            values: Some(values.into()),
            ..Self::default()
        }
    }

    /// The variants taking a value of the option `option_id` other than those of `kept`.
    pub fn unpicked(option_id: ProductVersionOptionId, kept: impl Into<Vec<ReferentialEntryId>>) -> Self {
        Self {
            option: Some(option_id),
            excluded_values: Some(kept.into()),
            ..Self::default()
        }
    }

    /// This filter narrowed to the variants of the version `product_version_id`.
    pub fn with_product_version(mut self, product_version_id: ProductVersionId) -> Self {
        self.product_version = Some(product_version_id);
        self
    }
}

impl SkuPreview {
    /// The preview of `sku`, the SKU some values make, given `numbered`, the SKU a new variant with them would get,
    /// and whether another variant takes these values.
    pub fn new(sku: Option<Sku>, numbered: Option<Sku>, values_taken: bool) -> Self {
        match (sku, numbered) {
            (None, _) => Self::None,
            (Some(sku), _) if values_taken => Self::ValuesTaken { sku },
            (Some(sku), Some(numbered)) if numbered != sku => Self::Numbered { sku: numbered },
            (Some(sku), _) => Self::Free { sku },
        }
    }
}

impl Identity for ProductVariant {
    type Id = ProductVariantId;

    const TABLE: &'static str = "product_variants";
}

impl Entity for ProductVariant {
    type Context = ProductVariantContext;
    type New = (ProductVersionId, NewProductVariant);
    type Patch = ProductVariantPatch;

    /// Fails with [`ProductVariantError::InvalidValues`] when its changed values are not one of each option of its
    /// version that uses values, among those it uses, and with [`Error::UniqueViolation`] when another variant of its
    /// version takes them.
    fn validate(mut self, context: &Self::Context) -> Result<Validated<Self>, Error> {
        self.values.sort_by_key(|value| value.option_id);

        if context.current_values.as_ref() != Some(&self.values) {
            self.values = context
                .options
                .sort_values(&self.values)?
                .ok_or(ProductVariantError::InvalidValues)?;

            if context.taken_values.contains(&self.values) {
                return Err(Error::UniqueViolation(UniqueViolationKind::VariantValues));
            }
        }

        Ok(Validated::new(self))
    }
}

impl ChildOf<ProductVersion> for ProductVariant {
    fn parent_id(&self) -> Option<ProductVersionId> {
        Some(self.product_version_id)
    }
}

impl ProductVariant {
    /// The variants among `ids`, or every variant without them, that `filter` keeps, ordered by version, then the
    /// active ones before the archived ones, then SKU, from `offset`, at most `limit`.
    fn query<'q>(
        filter: ProductVariantFilter,
        ids: Option<&'q [ProductVariantId]>,
        offset: usize,
        limit: Option<NonZeroUsize>,
    ) -> QueryAs<'q, Postgres, Record<Self>, PgArguments> {
        sqlx::query_as(
            "SELECT product_variants.*, \
             coalesce(variant_values.option_ids, '{}') AS option_ids, \
             coalesce(variant_values.value_ids, '{}') AS value_ids \
             FROM product_variants \
             LEFT JOIN LATERAL (SELECT array_agg(option_id ORDER BY option_id) AS option_ids, \
                array_agg(entry_id ORDER BY option_id) AS value_ids \
                FROM product_variant_values WHERE variant_id = product_variants.id) AS variant_values ON true \
             WHERE ($1::bigint IS NULL OR product_version_id = $1) AND ($2::bigint[] IS NULL OR id = ANY($2)) \
             AND (NOT $7 OR product_version_id IN (SELECT current_version_id FROM products)) \
             AND ($5::bigint IS NULL AND $6::bigint IS NULL AND $8::bigint[] IS NULL AND $9::bigint[] IS NULL \
                OR EXISTS (SELECT FROM product_variant_values AS taken \
                WHERE taken.variant_id = product_variants.id AND ($5::bigint IS NULL OR taken.option_id = $5) \
                AND ($6::bigint IS NULL OR taken.entry_id = $6) \
                AND ($8::bigint[] IS NULL OR taken.entry_id = ANY($8)) \
                AND ($9::bigint[] IS NULL OR NOT taken.entry_id = ANY($9)))) \
             ORDER BY product_version_id, archived, sku, id LIMIT $3 OFFSET $4",
        )
        .bind(filter.product_version)
        .bind(ids)
        .bind(limit.map(|limit| limit.get().to_sql()))
        .bind(offset.to_sql())
        .bind(filter.option)
        .bind(filter.value)
        .bind(filter.current)
        .bind(filter.values)
        .bind(filter.excluded_values)
    }
}

impl FromRow<'_, PgRow> for ProductVariant {
    fn from_row(row: &PgRow) -> Result<Self, sqlx::Error> {
        let option_ids: Vec<ProductVersionOptionId> = row.try_get("option_ids")?;
        let value_ids: Vec<ReferentialEntryId> = row.try_get("value_ids")?;

        Ok(Self {
            product_version_id: row.try_get("product_version_id")?,
            values: option_ids
                .into_iter()
                .zip(value_ids)
                .map(|(option_id, value_id)| ProductVariantValue { option_id, value_id })
                .collect(),
            sku: row.try_get("sku")?,
            photo_file_id: row.try_get("photo_file_id")?,
            price: row.try_get("price")?,
            length: row.try_get("length")?,
            width: row.try_get("width")?,
            height: row.try_get("height")?,
            weight: row.try_get("weight")?,
            archived: row.try_get("archived")?,
        })
    }
}

impl<C: Connection> Handle<'_, C, ProductVariant, AsRepository> {
    /// Changes a variant as [`Repository::patch`] does. Fails with [`Error::NotFound`] if the product
    /// has no such version or the version has no such variant.
    pub async fn patch_for_product(
        mut self,
        product: ProductId,
        version: ProductVersionId,
        id: ProductVariantId,
        patch: ProductVariantPatch,
    ) -> Result<Record<ProductVariant>, Error> {
        let mut transaction = self.begin().await?;

        transaction
            .repository::<ProductVersion>()
            .child(product)
            .lock(version)
            .await?;

        let current = transaction
            .repository::<ProductVariant>()
            .lock_in_version(version, id)
            .await?;

        let record = transaction
            .repository::<ProductVariant>()
            .patch_locked(id, current, patch)
            .await?;

        transaction.commit().await?;

        Ok(record)
    }

    /// Locks the variant under its already locked version.
    async fn lock_in_version(
        mut self,
        version: ProductVersionId,
        id: ProductVariantId,
    ) -> Result<ProductVariant, Error> {
        sqlx::query("SELECT FROM product_variants WHERE id = $1 AND product_version_id = $2 FOR UPDATE")
            .bind(id)
            .bind(version)
            .fetch_optional(self.executor())
            .await?
            .ok_or(Error::NotFound)?;

        Ok(self.fetch_by_id(id).await?.data)
    }

    async fn validation_context(
        mut self,
        current: Option<Record<ProductVariant>>,
        row: &ProductVariant,
    ) -> Result<ProductVariantContext, Error> {
        let id = current.as_ref().map(|record| record.id);

        let current_values = match current {
            Some(current) => {
                if let Some(photo) = row.photo_file_id
                    && Some(photo) != current.photo_file_id
                {
                    FileField::Photo.check(&mut **self, photo).await?;
                }

                Some(current.data.values)
            }
            None => None,
        };

        if current_values.as_ref().is_some_and(|values| {
            values.len() == row.values.len() && values.iter().all(|value| row.values.contains(value))
        }) {
            return Ok(ProductVariantContext {
                current_values,
                ..ProductVariantContext::default()
            });
        }

        let options = self
            .repository::<ProductVersionOption>()
            .find(ProductVersionOptionFilter::from_product_version(row.product_version_id))
            .await?;

        let variants = self
            .repository::<ProductVariant>()
            .find(ProductVariantFilter::from_product_version(row.product_version_id))
            .await?;

        let taken_values = variants
            .into_iter()
            .filter(|variant| Some(variant.id) != id)
            .map(|variant| variant.data.values)
            .collect();

        Ok(ProductVariantContext {
            current_values,
            options,
            taken_values,
        })
    }

    /// Stores `variant` with its values and returns its identifier. Fails with [`Error::UniqueViolation`] when another
    /// variant of its version has its SKU, with [`Error::ForeignKeyViolation`] when its photo is missing or protected,
    /// and with [`Error::InvalidValue`] when its photo is not an image.
    async fn store(mut self, variant: &ProductVariant) -> Result<ProductVariantId, Error> {
        if let Some(id) = variant.photo_file_id {
            FileField::Photo.check(&mut **self, id).await?;
        }

        let id = sqlx::query_scalar(
            "INSERT INTO product_variants \
             (product_version_id, sku, photo_file_id, price, length, width, height, weight, archived) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9) RETURNING id",
        )
        .bind(variant.product_version_id)
        .bind(&variant.sku)
        .bind(variant.photo_file_id)
        .bind(variant.price)
        .bind(variant.length)
        .bind(variant.width)
        .bind(variant.height)
        .bind(variant.weight)
        .bind(variant.archived)
        .fetch_one(self.executor())
        .await?;

        self.repository::<ProductVariant>()
            .set_values(id, &variant.values)
            .await?;

        Ok(id)
    }

    /// Gives the version `to` a copy of each variant of the version `from`, keeping its SKU and its recipe, its values
    /// taking the options of `to` that `option_copies` gives for each option of `from`, and linking the same photo.
    pub(super) async fn copy_all(
        mut self,
        from: ProductVersionId,
        to: ProductVersionId,
        option_copies: &HashMap<ProductVersionOptionId, ProductVersionOptionId>,
    ) -> Result<(), Error> {
        let mut transaction = self.begin().await?;

        let sources = transaction
            .repository::<ProductVariant>()
            .find(ProductVariantFilter::from_product_version(from))
            .await?;

        for Record {
            id: source_id,
            data: source,
        } in sources
        {
            let values = source
                .values
                .iter()
                .map(|value| ProductVariantValue {
                    option_id: option_copies[&value.option_id],
                    value_id: value.value_id,
                })
                .collect();

            let variant = ProductVariant {
                product_version_id: to,
                values,
                photo_file_id: source.photo_file_id,
                ..source
            };

            let id = transaction.repository::<ProductVariant>().store(&variant).await?;

            transaction.repository::<RecipeLine>().copy_all(source_id, id).await?;
        }

        transaction.commit().await?;

        Ok(())
    }

    /// Gives the variant `id` the values `values`, replacing those it had.
    async fn set_values(mut self, id: ProductVariantId, values: &[ProductVariantValue]) -> Result<(), Error> {
        let option_ids: Vec<ProductVersionOptionId> = values.iter().map(|value| value.option_id).collect();
        let value_ids: Vec<ReferentialEntryId> = values.iter().map(|value| value.value_id).collect();

        sqlx::query("DELETE FROM product_variant_values WHERE variant_id = $1")
            .bind(id)
            .execute(self.executor())
            .await?;

        sqlx::query(
            "INSERT INTO product_variant_values (variant_id, option_id, entry_id) \
             SELECT $1, unnest($2::bigint[]), unnest($3::bigint[])",
        )
        .bind(id)
        .bind(&option_ids)
        .bind(&value_ids)
        .execute(self.executor())
        .await?;

        Ok(())
    }
}

impl Handle<'_, Transaction<'_>, ProductVariant, AsRepository> {
    async fn patch_locked(
        mut self,
        id: ProductVariantId,
        current: ProductVariant,
        patch: ProductVariantPatch,
    ) -> Result<Record<ProductVariant>, Error> {
        let mut row = current.clone();

        row.apply(patch);

        let context = self
            .repository::<ProductVariant>()
            .validation_context(Some(Record { id, data: current }), &row)
            .await?;

        let row = row.validate(&context)?;

        self.save(id, row, context.current_values.as_deref()).await
    }

    async fn save(
        mut self,
        id: ProductVariantId,
        row: Validated<ProductVariant>,
        current_values: Option<&[ProductVariantValue]>,
    ) -> Result<Record<ProductVariant>, Error> {
        let result = sqlx::query(
            "UPDATE product_variants SET sku = $2, photo_file_id = $3, price = $4, length = $5, width = $6, \
             height = $7, weight = $8, archived = $9 WHERE id = $1 AND product_version_id = $10",
        )
        .bind(id)
        .bind(&row.sku)
        .bind(row.photo_file_id)
        .bind(row.price)
        .bind(row.length)
        .bind(row.width)
        .bind(row.height)
        .bind(row.weight)
        .bind(row.archived)
        .bind(row.product_version_id)
        .execute(self.executor())
        .await?;

        if result.rows_affected() == 0 {
            return Err(Error::NotFound);
        }

        if current_values != Some(row.values.as_slice()) {
            self.set_values(id, &row.values).await?;
        }

        Ok(Record {
            id,
            data: row.into_inner(),
        })
    }
}

impl CopyFrom for ProductVariant {
    type Options = ProductVariantCopy;

    fn copy_from(Record { id, data: source }: Record<Self>, copy: Self::Options) -> Self::New {
        let new = NewProductVariant {
            values: copy.values,
            photo_file_id: source.photo_file_id.filter(|_| copy.copy_characteristics),
            price: copy.price.unwrap_or(source.price),
            length: source.length.filter(|_| copy.copy_characteristics),
            width: source.width.filter(|_| copy.copy_characteristics),
            height: source.height.filter(|_| copy.copy_characteristics),
            weight: source.weight.filter(|_| copy.copy_characteristics),
            copy_recipe_from: copy.copy_recipe.then_some(id),
            sku: copy.sku,
        };

        (source.product_version_id, new)
    }
}

impl<C: Connection> ReadOnlyRepository<ProductVariant> for C {
    type Filter = ProductVariantFilter;

    async fn find(&mut self, filter: ProductVariantFilter) -> Result<Vec<Record<ProductVariant>>, Error> {
        Ok(ProductVariant::query(filter, None, 0, None)
            .fetch_all(self.executor())
            .await?)
    }

    async fn fetch_by_id(&mut self, id: ProductVariantId) -> Result<Record<ProductVariant>, Error> {
        ProductVariant::query(ProductVariantFilter::default(), Some(&[id]), 0, None)
            .fetch_optional(self.executor())
            .await?
            .ok_or(Error::NotFound)
    }

    async fn fetch_many(&mut self, ids: &[ProductVariantId]) -> Result<Vec<Record<ProductVariant>>, Error> {
        Ok(
            ProductVariant::query(ProductVariantFilter::default(), Some(ids), 0, None)
                .fetch_all(self.executor())
                .await?,
        )
    }

    async fn fetch_scan(&mut self, offset: usize, size: NonZeroUsize) -> Result<Vec<Record<ProductVariant>>, Error> {
        Ok(
            ProductVariant::query(ProductVariantFilter::default(), None, offset, Some(size))
                .fetch_all(self.executor())
                .await?,
        )
    }
}

impl<C: Connection> Repository<ProductVariant> for C {
    /// Adds a variant to the version with the given SKU. Fails with [`Error::NotFound`] for a missing version,
    /// [`Error::InvalidValue`] for a missing SKU, a photo other than an image or values that do not supply one
    /// allowed value per option that uses values. [`Error::UniqueViolation`] means another variant of the version
    /// has the same values or SKU. [`Error::ForeignKeyViolation`] means the photo is missing or protected or the
    /// recipe source does not exist.
    async fn insert(
        &mut self,
        (product_version_id, new): &(ProductVersionId, NewProductVariant),
    ) -> Result<Record<ProductVariant>, Error> {
        let mut transaction = self.begin().await?;

        transaction
            .repository::<ProductVersion>()
            .lock(*product_version_id)
            .await?;

        let sku = new.sku.clone().ok_or(ProductVariantError::NoSku)?;

        let variant = ProductVariant {
            product_version_id: *product_version_id,
            values: new.values.clone(),
            sku,
            photo_file_id: new.photo_file_id,
            price: new.price,
            length: new.length,
            width: new.width,
            height: new.height,
            weight: new.weight,
            archived: false,
        };

        let context = transaction
            .repository::<ProductVariant>()
            .context(None, &variant)
            .await?;

        let variant = variant.validate(&context)?.into_inner();
        let id = transaction.repository::<ProductVariant>().store(&variant).await?;

        if let Some(source_id) = new.copy_recipe_from {
            transaction
                .repository::<ProductVariant>()
                .ensure_exists(source_id)
                .await
                .map_err(|error| match error {
                    Error::NotFound => Error::ForeignKeyViolation,
                    error => error,
                })?;

            transaction.repository::<RecipeLine>().copy_all(source_id, id).await?;
        }

        transaction.commit().await?;

        Ok(Record { id, data: variant })
    }

    async fn lock(&mut self, id: ProductVariantId) -> Result<ProductVariant, Error> {
        let version = sqlx::query_scalar("SELECT product_version_id FROM product_variants WHERE id = $1")
            .bind(id)
            .fetch_optional(self.executor())
            .await?
            .ok_or(Error::NotFound)?;

        Repository::<ProductVersion>::lock(self, version).await?;

        self.repository::<ProductVariant>().lock_in_version(version, id).await
    }

    async fn patch(
        &mut self,
        id: ProductVariantId,
        patch: ProductVariantPatch,
    ) -> Result<Record<ProductVariant>, Error> {
        let mut transaction = self.begin().await?;
        let current = transaction.repository::<ProductVariant>().lock(id).await?.into_inner();

        let record = transaction
            .repository::<ProductVariant>()
            .patch_locked(id, current, patch)
            .await?;

        transaction.commit().await?;

        Ok(record)
    }

    async fn context(
        &mut self,
        id: Option<ProductVariantId>,
        row: &ProductVariant,
    ) -> Result<ProductVariantContext, Error> {
        let current = match id {
            Some(id) => Some(self.repository::<ProductVariant>().fetch_by_id(id).await?),
            None => None,
        };

        self.repository::<ProductVariant>()
            .validation_context(current, row)
            .await
    }

    /// Deletes the variant for good, with its recipe.
    async fn delete(&mut self, id: ProductVariantId) -> Result<(), Error> {
        let result = sqlx::query("DELETE FROM product_variants WHERE id = $1")
            .bind(id)
            .execute(self.executor())
            .await?;

        if result.rows_affected() == 0 {
            return Err(Error::NotFound);
        }

        Ok(())
    }
}

impl<C: Connection> Update<ProductVariant> for C {
    async fn update(
        &mut self,
        id: ProductVariantId,
        row: Validated<ProductVariant>,
    ) -> Result<Record<ProductVariant>, Error> {
        let mut transaction = self.begin().await?;

        let current = transaction.repository::<ProductVariant>().fetch_by_id(id).await?;

        let record = transaction
            .repository::<ProductVariant>()
            .save(id, row, Some(&current.values))
            .await?;

        transaction.commit().await?;

        Ok(record)
    }
}

#[cfg(test)]
mod tests {
    use sqlx::PgPool;

    use super::*;
    use crate::{
        Database,
        models::{NewProductVersionOption, NewReferentialEntry, Product, Referential, ReferentialEntry},
        testing::{
            assert_repository_contract, first_version, name, product, referential, store_catalogue, store_colours,
            store_environment,
        },
    };

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn filter_constructors_narrow_variants_by_option_and_values(pool: PgPool) {
        let mut database = Database::from(pool);
        let colours = store_colours(&mut database).await;

        store_catalogue(&mut database).await;

        let option_id = ProductVersionOptionId(colours.option);
        let cafe = ProductVariantId(colours.variants[0]);
        let ble = ProductVariantId(colours.variants[1]);

        let ids =
            |variants: Vec<Record<ProductVariant>>| variants.into_iter().map(|variant| variant.id).collect::<Vec<_>>();

        assert_eq!(
            ids(database
                .repository::<ProductVariant>()
                .find(ProductVariantFilter::from_option(option_id))
                .await
                .unwrap()),
            vec![ble, cafe]
        );
        assert_eq!(
            ids(database
                .repository::<ProductVariant>()
                .find(ProductVariantFilter::taking([colours.values[0]]))
                .await
                .unwrap()),
            vec![cafe]
        );
        assert_eq!(
            ids(database
                .repository::<ProductVariant>()
                .find(ProductVariantFilter::taking([colours.values[0], colours.values[1]]))
                .await
                .unwrap()),
            vec![ble, cafe]
        );
        assert!(
            database
                .repository::<ProductVariant>()
                .find(ProductVariantFilter::taking([colours.values[2]]))
                .await
                .unwrap()
                .is_empty()
        );
        assert!(
            database
                .repository::<ProductVariant>()
                .find(ProductVariantFilter::taking([]))
                .await
                .unwrap()
                .is_empty()
        );
        assert_eq!(
            ids(database
                .repository::<ProductVariant>()
                .find(ProductVariantFilter::unpicked(option_id, [colours.values[0]]))
                .await
                .unwrap()),
            vec![ble]
        );
        assert!(
            database
                .repository::<ProductVariant>()
                .find(ProductVariantFilter::unpicked(
                    option_id,
                    [colours.values[0], colours.values[1]]
                ))
                .await
                .unwrap()
                .is_empty()
        );
        assert_eq!(
            ids(database
                .repository::<ProductVariant>()
                .find(ProductVariantFilter::unpicked(option_id, []))
                .await
                .unwrap()),
            vec![ble, cafe]
        );
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn refused_copies_leave_the_variants_and_their_recipes_intact(pool: PgPool) {
        let mut database = Database::from(pool);
        let catalogue = store_catalogue(&mut database).await;
        let variants = database.repository::<ProductVariant>().fetch_all().await.unwrap();
        let lines = database.repository::<RecipeLine>().fetch_all().await.unwrap();
        let options = ProductVariantCopy {
            values: Vec::new(),
            price: None,
            copy_characteristics: true,
            copy_recipe: true,
            sku: None,
        };

        assert!(matches!(
            database
                .repository::<ProductVariant>()
                .copy(ProductVariantId(-1), options.clone())
                .await,
            Err(Error::NotFound)
        ));
        assert!(matches!(
            database
                .repository::<ProductVariant>()
                .copy(ProductVariantId(catalogue.product_variant), options)
                .await,
            Err(Error::InvalidValue(_))
        ));
        assert_eq!(
            database.repository::<ProductVariant>().fetch_all().await.unwrap(),
            variants
        );
        assert_eq!(database.repository::<RecipeLine>().fetch_all().await.unwrap(), lines);
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn archiving_keeps_the_stored_value_rows(pool: PgPool) {
        let mut database = Database::from(pool.clone());
        let colours = store_colours(&mut database).await;
        let id = ProductVariantId(colours.variants[0]);

        let value_row = || {
            sqlx::query_scalar::<_, String>("SELECT xmin::text FROM product_variant_values WHERE variant_id = $1")
                .bind(id)
                .fetch_one(&pool)
        };

        let original = value_row().await.unwrap();

        let archived = database
            .repository::<ProductVariant>()
            .patch(
                id,
                ProductVariantPatch {
                    archived: Some(true),
                    ..Default::default()
                },
            )
            .await
            .unwrap();

        assert!(archived.archived);
        assert_eq!(value_row().await.unwrap(), original);
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn a_failed_variant_patch_leaves_the_outer_transaction_usable(pool: PgPool) {
        let mut database = Database::from(pool);
        let colours = store_colours(&mut database).await;
        let product = ProductId(colours.product);
        let version = ProductVersionId(colours.product_version);
        let id = ProductVariantId(colours.variants[0]);
        let original = database.repository::<ProductVariant>().fetch_by_id(id).await.unwrap();
        let other = store_catalogue(&mut database).await;
        let mut transaction = database.begin().await.unwrap();

        let select = |value_id| ProductVariantPatch {
            values: Some(vec![ProductVariantValue {
                option_id: ProductVersionOptionId(colours.option),
                value_id,
            }]),
            archived: Some(true),
            ..Default::default()
        };

        for (parent, version) in [
            (ProductId(other.product), version),
            (ProductId(other.product), ProductVersionId(other.product_version)),
        ] {
            assert!(matches!(
                transaction
                    .repository::<ProductVariant>()
                    .patch_for_product(parent, version, id, select(colours.values[2]))
                    .await,
                Err(Error::NotFound)
            ));
        }

        assert!(matches!(
            transaction
                .repository::<ProductVariant>()
                .patch_for_product(product, version, id, select(colours.values[1]))
                .await,
            Err(Error::UniqueViolation(UniqueViolationKind::VariantValues))
        ));

        let duplicate = ProductVariantPatch {
            sku: Some(Sku::new("FLOOR-BL").unwrap()),
            ..select(colours.values[2])
        };

        assert!(matches!(
            transaction
                .repository::<ProductVariant>()
                .patch_for_product(product, version, id, duplicate)
                .await,
            Err(Error::UniqueViolation(_))
        ));
        assert_eq!(
            transaction
                .repository::<ProductVariant>()
                .fetch_by_id(id)
                .await
                .unwrap(),
            original
        );

        transaction
            .repository::<ProductVariant>()
            .patch_for_product(product, version, id, select(colours.values[2]))
            .await
            .unwrap();

        let saved = transaction
            .repository::<ProductVariant>()
            .fetch_by_id(id)
            .await
            .unwrap();

        assert!(saved.archived);
        assert_eq!(saved.values[0].value_id, colours.values[2]);

        transaction.rollback().await.unwrap();

        assert_eq!(
            database.repository::<ProductVariant>().fetch_by_id(id).await.unwrap(),
            original
        );
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn taking_the_variant_out_keeps_it_locked_until_rollback(pool: PgPool) {
        let mut database = Database::from(pool.clone());
        let colours = store_colours(&mut database).await;
        let id = ProductVariantId(colours.variants[0]);
        let mut transaction = database.begin().await.unwrap();

        let variant = transaction
            .repository::<ProductVariant>()
            .child(ProductVersionId(colours.product_version))
            .lock(id)
            .await
            .unwrap()
            .into_inner();

        let read_unlocked = || {
            sqlx::query_scalar::<_, ProductVariantId>(
                "SELECT id FROM product_variants WHERE id = $1 FOR UPDATE SKIP LOCKED",
            )
            .bind(id)
            .fetch_optional(&pool)
        };

        assert_eq!(variant.values[0].value_id, colours.values[0]);
        assert_eq!(read_unlocked().await.unwrap(), None);

        transaction.rollback().await.unwrap();

        assert_eq!(read_unlocked().await.unwrap(), Some(id));
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn a_variant_cannot_move_to_another_version(pool: PgPool) {
        let mut database = Database::from(pool);
        let catalogue = crate::testing::store_catalogue(&mut database).await;
        let mut transaction = database.begin().await.unwrap();
        let id = ProductVariantId(catalogue.product_variant);
        let mut variant = transaction
            .repository::<ProductVariant>()
            .lock(id)
            .await
            .unwrap()
            .into_inner();

        let other = transaction
            .repository::<ProductVersion>()
            .insert(&(
                crate::models::ProductId(catalogue.product),
                crate::models::NewProductVersion {
                    copy_variants: false,
                    ..Default::default()
                },
            ))
            .await
            .unwrap();

        variant.product_version_id = other.id;

        let context = transaction
            .repository::<ProductVariant>()
            .context(Some(id), &variant)
            .await
            .unwrap();

        assert!(matches!(
            transaction
                .repository::<ProductVariant>()
                .update(id, variant.validate(&context).unwrap())
                .await,
            Err(Error::NotFound)
        ));
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn follows_the_repository_contract(pool: PgPool) {
        let mut database = Database::from(pool);
        let workshop = store_environment(&mut database, "Workshop").await;
        let desk = database.repository::<Product>().insert(&product("Desk")).await.unwrap();

        let version = database
            .repository::<ProductVersion>()
            .insert(&(desk.id, first_version(workshop)))
            .await
            .unwrap();

        let couleur = database
            .repository::<Referential>()
            .insert(&referential("Couleur"))
            .await
            .unwrap();

        let mut colours = Vec::new();

        for label in ["Café", "Blé", "Lin"] {
            let colour = database
                .repository::<ReferentialEntry>()
                .insert(&(
                    couleur.id,
                    NewReferentialEntry {
                        name: name(label),
                        code: None,
                        shade: None,
                    },
                ))
                .await
                .unwrap();

            colours.push(colour.id);
        }

        let option = database
            .repository::<ProductVersionOption>()
            .insert(&(
                version.id,
                NewProductVersionOption {
                    referential_id: couleur.id,
                    name: None,
                    value_ids: colours.clone(),
                },
            ))
            .await
            .unwrap();

        let rows = [(colours[0], "CA"), (colours[1], "BL"), (colours[2], "LI")].map(|(value_id, code)| {
            let values = vec![ProductVariantValue {
                option_id: option.id,
                value_id,
            }];
            let sku = Sku::new(&format!("ORB-LAM-DES-{code}")).unwrap();

            (
                (
                    version.id,
                    NewProductVariant {
                        values: values.clone(),
                        photo_file_id: None,
                        price: None,
                        length: None,
                        width: None,
                        height: None,
                        weight: None,
                        copy_recipe_from: None,
                        sku: Some(sku.clone()),
                    },
                ),
                ProductVariant {
                    product_version_id: version.id,
                    values,
                    sku,
                    photo_file_id: None,
                    price: None,
                    length: None,
                    width: None,
                    height: None,
                    weight: None,
                    archived: false,
                },
            )
        });

        assert_repository_contract::<ProductVariant, _, _>(
            &mut database,
            rows,
            Clone::clone,
            || ProductVariantPatch {
                weight: Some(Some(Positive::new(Mass::from_grams(1200)).unwrap())),
                ..Default::default()
            },
            |row| row.weight = Some(Positive::new(Mass::from_grams(1200)).unwrap()),
            |row| &row.sku,
        )
        .await;
    }
}
