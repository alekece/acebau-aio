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
use thiserror::Error;

use crate::{
    Apply, Connection, Entity, Error, Executor, Handle, Identity, NewEntity, ReadOnlyRepository, Record, Repository,
    SqlCompat, Transaction, UniqueViolationKind, Validated,
    handle::AsRepository,
    models::{
        File, FileId, ProductId, ProductVersion, ProductVersionId, ProductVersionOption, ProductVersionOptionFilter,
        ProductVersionOptionId, ProductVersionOptionsExt, RecipeLine, ReferentialEntryId,
    },
    types::{NonNegative, Positive, Sku, SkuPattern},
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
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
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
pub struct ProductVariant {
    /// The version it is a variant of; it never changes.
    pub product_version_id: ProductVersionId,
    /// Its values, one per option of its version, in the order of the options. An option has none when it was given
    /// values after the variant; deleting a value deletes the variants taking it.
    pub values: Vec<ProductVariantValue>,
    /// Its SKU, unique within its version: made at creation from the settings' SKU pattern and the codes of its
    /// product and its values, and kept when they change.
    pub sku: Sku,
    /// Its photo, when it has one.
    pub photo_file_id: Option<FileId>,
    /// Its price excluding VAT, when it differs from its version's.
    pub price: Option<NonNegative<Price>>,
    /// Its length once packed.
    pub length: Option<Positive<Length>>,
    /// Its width once packed.
    pub width: Option<Positive<Length>>,
    /// Its height once packed.
    pub height: Option<Positive<Length>>,
    /// Its weight once packed.
    pub weight: Option<Positive<Mass>>,
    /// Whether it is archived: withdrawn from sale, keeping its SKU and values, until it is restored.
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
    /// Its price excluding VAT, when it differs from its version's.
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
    /// Whether it takes its source's price; `true` by default.
    #[cfg_attr(feature = "serde", serde(default = "crate::serde::boolean_true"))]
    pub copy_price: bool,
    /// Whether it takes its source's photo, as a copy sharing its content that either variant can replace without
    /// changing the other, and its packed dimensions and weight; `true` by default.
    #[cfg_attr(feature = "serde", serde(default = "crate::serde::boolean_true"))]
    pub copy_characteristics: bool,
    /// Whether it takes copies of its source's recipe lines; `true` by default.
    #[cfg_attr(feature = "serde", serde(default = "crate::serde::boolean_true"))]
    pub copy_recipe: bool,
    /// Its SKU, which only the server sets.
    #[cfg_attr(feature = "serde", serde(skip))]
    pub sku: Option<Sku>,
}

/// The fields of a variant to change; a field left out keeps its value, and `null` removes the photo, gives the
/// variant its version's price or clears a packed dimension. Its SKU is kept unless the server regenerates it.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Deserialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct ProductVariantPatch {
    /// All its values, as [`NewProductVariant::values`] gives them.
    #[cfg_attr(
        feature = "serde",
        serde(default, deserialize_with = "::serde_with::rust::unwrap_or_skip::deserialize")
    )]
    #[cfg_attr(feature = "utoipa", schema(nullable = false))]
    pub values: Option<Vec<ProductVariantValue>>,
    #[cfg_attr(feature = "serde", serde(default, with = "::serde_with::rust::double_option"))]
    #[cfg_attr(feature = "utoipa", schema(nullable = true))]
    pub photo_file_id: Option<Option<FileId>>,
    #[cfg_attr(feature = "serde", serde(default, with = "::serde_with::rust::double_option"))]
    #[cfg_attr(feature = "utoipa", schema(nullable = true))]
    pub price: Option<Option<NonNegative<Price>>>,
    #[cfg_attr(feature = "serde", serde(default, with = "::serde_with::rust::double_option"))]
    #[cfg_attr(feature = "utoipa", schema(nullable = true))]
    pub length: Option<Option<Positive<Length>>>,
    #[cfg_attr(feature = "serde", serde(default, with = "::serde_with::rust::double_option"))]
    #[cfg_attr(feature = "utoipa", schema(nullable = true))]
    pub width: Option<Option<Positive<Length>>>,
    #[cfg_attr(feature = "serde", serde(default, with = "::serde_with::rust::double_option"))]
    #[cfg_attr(feature = "utoipa", schema(nullable = true))]
    pub height: Option<Option<Positive<Length>>>,
    #[cfg_attr(feature = "serde", serde(default, with = "::serde_with::rust::double_option"))]
    #[cfg_attr(feature = "utoipa", schema(nullable = true))]
    pub weight: Option<Option<Positive<Mass>>>,
    /// `true` archives the variant, `false` restores it.
    #[cfg_attr(
        feature = "serde",
        serde(default, deserialize_with = "::serde_with::rust::unwrap_or_skip::deserialize")
    )]
    #[cfg_attr(feature = "utoipa", schema(nullable = false))]
    pub archived: Option<bool>,
    /// Its new SKU, which only the server sets, when it regenerates it.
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

/// The values of a variant whose SKU to preview, the pattern to make it from, and the variant to leave out of the
/// checks.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Deserialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct SkuPreviewRequest {
    /// The variant's values, at most one of each option of the version that uses values.
    pub values: Vec<ProductVariantValue>,
    /// The pattern to make the SKU from instead of the settings' one.
    #[cfg_attr(feature = "serde", serde(default))]
    pub pattern: Option<SkuPattern>,
    /// A variant of the version whose values and SKU the checks leave out, such as the one these values are for.
    #[cfg_attr(feature = "serde", serde(default))]
    pub excluded_variant_id: Option<ProductVariantId>,
}

/// Which variants of product versions to find: every one, or only those of a version, taking a value of an option,
/// taking a value, or several of these.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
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
}

impl ProductVariantFilter {
    /// The variants of the version `product_version_id`.
    pub fn from_product_version(product_version_id: ProductVersionId) -> Self {
        Self::default().with_product_version(product_version_id)
    }

    /// This filter narrowed to the variants of the version `product_version_id`.
    pub const fn with_product_version(mut self, product_version_id: ProductVersionId) -> Self {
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
}

/// The version's options and existing variants against which a whole variant is checked.
#[derive(Default)]
pub struct VariantContext {
    options: Vec<Record<ProductVersionOption>>,
    previous_values: Option<Vec<ProductVariantValue>>,
    siblings: Vec<Record<ProductVariant>>,
}

fn same_values(first: &[ProductVariantValue], second: &[ProductVariantValue]) -> bool {
    let mut first = first.to_vec();
    let mut second = second.to_vec();
    first.sort_unstable();
    second.sort_unstable();
    first == second
}

impl Entity for ProductVariant {
    type Context = VariantContext;
    type New = (ProductVersionId, NewProductVariant);
    type Effect = Vec<String>;
    fn validate(mut self, context: &Self::Context) -> Result<Validated<Self>, Error> {
        if let Some(previous) = context
            .previous_values
            .as_ref()
            .filter(|previous| same_values(previous, &self.values))
        {
            self.values = previous.clone();
        } else {
            self.values = context
                .options
                .sort_values(&self.values)?
                .ok_or(ProductVariantError::InvalidValues)?;
        }
        if context
            .siblings
            .iter()
            .any(|other| same_values(&other.values, &self.values))
        {
            return Err(Error::UniqueViolation(UniqueViolationKind::VariantValues));
        }
        if context.siblings.iter().any(|other| other.sku == self.sku) {
            return Err(Error::UniqueViolation(UniqueViolationKind::Sku));
        }
        Ok(Validated::new(self))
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
             AND ($5::bigint IS NULL AND $6::bigint IS NULL OR EXISTS (SELECT FROM product_variant_values AS taken \
                WHERE taken.variant_id = product_variants.id AND ($5::bigint IS NULL OR taken.option_id = $5) \
                AND ($6::bigint IS NULL OR taken.entry_id = $6))) \
             ORDER BY product_version_id, archived, sku, id LIMIT $3 OFFSET $4",
        )
        .bind(filter.product_version)
        .bind(ids)
        .bind(limit.map(|limit| limit.get().to_sql()))
        .bind(offset.to_sql())
        .bind(filter.option)
        .bind(filter.value)
        .bind(filter.current)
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
    /// Stores `variant` with its values and returns its identifier. Fails with [`Error::UniqueViolation`] when another
    /// variant of its version has its SKU, and with [`Error::ForeignKeyViolation`] when its photo does not exist.
    async fn insert_with_values(mut self, variant: &Validated<ProductVariant>) -> Result<ProductVariantId, Error> {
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

    /// A copy of the photo `photo_file_id`, when there is one, sharing its content.
    async fn copy_photo(mut self, photo_file_id: Option<FileId>) -> Result<Option<FileId>, Error> {
        match photo_file_id {
            Some(photo_file_id) => Ok(Some(self.repository::<File>().copy(photo_file_id).await?.id)),
            None => Ok(None),
        }
    }

    /// Gives the version `to` a copy of each variant of the version `from`, keeping its SKU and its recipe, its values
    /// taking the options of `to` that `option_copies` gives for each option of `from`, and its photo as a copy sharing
    /// its content.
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
        let siblings = transaction
            .repository::<ProductVariant>()
            .find(ProductVariantFilter::from_product_version(to))
            .await?;
        let mut context = VariantContext {
            siblings,
            ..Default::default()
        };

        for Record {
            id: source_id,
            data: source,
        } in sources
        {
            let photo_file_id = transaction
                .repository::<ProductVariant>()
                .copy_photo(source.photo_file_id)
                .await?;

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
                photo_file_id,
                ..source
            };

            context.previous_values = Some(variant.values.clone());
            let variant = variant.validate(&context)?;
            let id = transaction
                .repository::<ProductVariant>()
                .insert_with_values(&variant)
                .await?;
            context.siblings.push(Record {
                id,
                data: variant.clone().into_inner(),
            });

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

    /// The product and the version the variant `id` belongs to. Fails with [`Error::NotFound`] when it does not exist.
    async fn parents_of(mut self, id: ProductVariantId) -> Result<(ProductId, ProductVersionId), Error> {
        sqlx::query_as(
            "SELECT product_versions.product_id, product_versions.id FROM product_variants \
             JOIN product_versions ON product_versions.id = product_variants.product_version_id \
             WHERE product_variants.id = $1",
        )
        .bind(id)
        .fetch_optional(self.executor())
        .await?
        .ok_or(Error::NotFound)
    }

    /// The variant `id` of the version `product_version_id` of the product `product_id`. Fails with
    /// [`Error::NotFound`] when the product has no such version or the version no such variant.
    pub async fn fetch_of(
        mut self,
        product_id: ProductId,
        product_version_id: ProductVersionId,
        id: ProductVariantId,
    ) -> Result<Record<ProductVariant>, Error> {
        let mut transaction = self.begin().await?;

        transaction
            .repository::<ProductVersion>()
            .fetch_of(product_id, product_version_id)
            .await?;

        let variant = ProductVariant::query(
            ProductVariantFilter::from_product_version(product_version_id),
            Some(&[id]),
            0,
            None,
        )
        .fetch_optional(transaction.executor())
        .await?
        .ok_or(Error::NotFound)?;

        transaction.commit().await?;

        Ok(variant)
    }

    /// Adds to the version `product_version_id` of the product `product_id` a copy of its variant `id`, as `copy`
    /// describes, with the SKU it gives. Fails with [`Error::NotFound`] when the product has no such version or
    /// the version no such variant, and otherwise as [`Repository::insert`] does.
    pub async fn copy_of(
        mut self,
        product_id: ProductId,
        product_version_id: ProductVersionId,
        id: ProductVariantId,
        copy: ProductVariantCopy,
    ) -> Result<Record<ProductVariant>, Error> {
        let mut transaction = self.begin().await?;

        let source = transaction
            .repository::<ProductVariant>()
            .fetch_of(product_id, product_version_id, id)
            .await?;

        let new = if copy.copy_characteristics {
            NewProductVariant {
                values: copy.values,
                photo_file_id: transaction
                    .repository::<ProductVariant>()
                    .copy_photo(source.photo_file_id)
                    .await?,
                price: source.price.filter(|_| copy.copy_price),
                length: source.length,
                width: source.width,
                height: source.height,
                weight: source.weight,
                copy_recipe_from: copy.copy_recipe.then_some(id),
                sku: copy.sku,
            }
        } else {
            NewProductVariant {
                values: copy.values,
                photo_file_id: None,
                price: source.price.filter(|_| copy.copy_price),
                length: None,
                width: None,
                height: None,
                weight: None,
                copy_recipe_from: copy.copy_recipe.then_some(id),
                sku: copy.sku,
            }
        };

        let variant = transaction
            .repository::<ProductVariant>()
            .insert(&(product_version_id, new))
            .await?;

        transaction.commit().await?;

        Ok(variant)
    }

    /// Changes the variant `id` of the version `product_version_id` of the product `product_id` as
    /// [`Repository::patch`] does and returns the storage keys of the files it removes. Fails with
    /// [`Error::NotFound`] when the product has no such version or the version no such variant.
    /// After the outermost transaction commits, check which keys are still kept before discarding contents.
    pub async fn patch_of(
        mut self,
        product_id: ProductId,
        product_version_id: ProductVersionId,
        id: ProductVariantId,
        patch: ProductVariantPatch,
    ) -> Result<(Record<ProductVariant>, Vec<String>), Error> {
        let mut transaction = self.begin().await?;
        transaction
            .repository::<ProductVersion>()
            .lock_in(Some(product_id), product_version_id)
            .await?;

        transaction
            .repository::<ProductVariant>()
            .fetch_of(product_id, product_version_id, id)
            .await?;

        let result = Repository::<ProductVariant>::patch(&mut transaction, id, patch).await?;
        transaction.commit().await?;
        Ok(result)
    }

    /// Deletes the variant `id` of the version `product_version_id` of the product `product_id` as
    /// [`Repository::delete`] does and returns the storage keys of the files it removes. Fails with
    /// [`Error::NotFound`] when the product has no such version or the version no such variant.
    /// After the outermost transaction commits, check which keys are still kept before discarding contents.
    pub async fn delete_of(
        mut self,
        product_id: ProductId,
        product_version_id: ProductVersionId,
        id: ProductVariantId,
    ) -> Result<Vec<String>, Error> {
        let mut transaction = self.begin().await?;

        let photo_file_id: Option<FileId> = sqlx::query_scalar(
            "DELETE FROM product_variants USING product_versions \
             WHERE product_variants.id = $1 AND product_version_id = $2 \
             AND product_versions.id = product_variants.product_version_id AND product_versions.product_id = $3 \
             RETURNING photo_file_id",
        )
        .bind(id)
        .bind(product_version_id)
        .bind(product_id)
        .fetch_optional(transaction.executor())
        .await?
        .ok_or(Error::NotFound)?;

        let removed_file_keys = transaction
            .repository::<File>()
            .delete_unheld(photo_file_id.as_slice())
            .await?;

        transaction.commit().await?;

        Ok(removed_file_keys)
    }

    /// Deletes for good the variants `ids`, with their photos unless something else holds them, and returns the
    /// storage keys of the files it removes.
    async fn delete_many(mut self, ids: &[ProductVariantId]) -> Result<Vec<String>, Error> {
        let mut transaction = self.begin().await?;

        let photo_file_ids: Vec<Option<FileId>> =
            sqlx::query_scalar("DELETE FROM product_variants WHERE id = ANY($1) RETURNING photo_file_id")
                .bind(ids)
                .fetch_all(transaction.executor())
                .await?;

        let photo_file_ids: Vec<FileId> = photo_file_ids.into_iter().flatten().collect();
        let removed_file_keys = transaction.repository::<File>().delete_unheld(&photo_file_ids).await?;

        transaction.commit().await?;

        Ok(removed_file_keys)
    }

    /// Deletes for good the variants taking a value of the option `option_id` other than those of `kept`, as
    /// [`delete_many`](Self::delete_many) does.
    pub(super) async fn delete_unpicked(
        mut self,
        option_id: ProductVersionOptionId,
        kept: &[ReferentialEntryId],
    ) -> Result<Vec<String>, Error> {
        let ids: Vec<ProductVariantId> = sqlx::query_scalar(
            "SELECT variant_id FROM product_variant_values WHERE option_id = $1 AND NOT entry_id = ANY($2)",
        )
        .bind(option_id)
        .bind(kept)
        .fetch_all(self.executor())
        .await?;

        self.repository::<ProductVariant>().delete_many(&ids).await
    }

    /// Deletes for good the variants taking one of the values `value_ids`, as [`delete_many`](Self::delete_many)
    /// does.
    pub(super) async fn delete_taking(mut self, value_ids: &[ReferentialEntryId]) -> Result<Vec<String>, Error> {
        let ids: Vec<ProductVariantId> =
            sqlx::query_scalar("SELECT DISTINCT variant_id FROM product_variant_values WHERE entry_id = ANY($1)")
                .bind(value_ids)
                .fetch_all(self.executor())
                .await?;

        self.repository::<ProductVariant>().delete_many(&ids).await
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

    async fn count(&mut self) -> Result<usize, Error> {
        let count = sqlx::query_scalar("SELECT count(*) FROM product_variants")
            .fetch_one(self.executor())
            .await?;

        usize::from_sql(count)
    }

    async fn fetch_scan(&mut self, offset: usize, size: NonZeroUsize) -> Result<Vec<Record<ProductVariant>>, Error> {
        Ok(
            ProductVariant::query(ProductVariantFilter::default(), None, offset, Some(size))
                .fetch_all(self.executor())
                .await?,
        )
    }
}

impl NewEntity<ProductVariant> for (ProductVersionId, NewProductVariant) {
    async fn insert_into<C: Repository<ProductVariant>>(
        &self,
        connection: &mut C,
    ) -> Result<Record<ProductVariant>, Error> {
        let (product_version_id, new) = self;
        let mut transaction = connection.begin().await?;
        transaction
            .repository::<ProductVersion>()
            .lock_in(None, *product_version_id)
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

        let row = Repository::<ProductVariant>::validate_row(&mut transaction, variant, None).await?;
        let record = Repository::<ProductVariant>::insert(&mut transaction, row).await?;
        if let Some(source_id) = new.copy_recipe_from {
            transaction
                .repository::<ProductVariant>()
                .ensure_exists(source_id)
                .await
                .map_err(|error| match error {
                    Error::NotFound => Error::ForeignKeyViolation,
                    error => error,
                })?;

            transaction
                .repository::<RecipeLine>()
                .copy_all(source_id, record.id)
                .await?;
        }

        transaction.commit().await?;
        Ok(record)
    }
}

impl Apply for ProductVariant {
    type Patch = ProductVariantPatch;

    async fn apply(self, patch: Self::Patch, _: &mut Transaction<'_>) -> Result<Self, Error> {
        let product_version_id = self.product_version_id;
        let values = patch.values.unwrap_or(self.values);

        Ok(ProductVariant {
            product_version_id,
            values,
            sku: patch.sku.unwrap_or(self.sku),
            photo_file_id: patch.photo_file_id.unwrap_or(self.photo_file_id),
            price: patch.price.unwrap_or(self.price),
            length: patch.length.unwrap_or(self.length),
            width: patch.width.unwrap_or(self.width),
            height: patch.height.unwrap_or(self.height),
            weight: patch.weight.unwrap_or(self.weight),
            archived: patch.archived.unwrap_or(self.archived),
        })
    }
}

impl<C: Connection> Repository<ProductVariant> for C {
    async fn context(
        &mut self,
        row: &ProductVariant,
        stored: Option<&Record<ProductVariant>>,
    ) -> Result<VariantContext, Error> {
        self.repository::<ProductVersion>()
            .lock_in(None, row.product_version_id)
            .await?;
        let previous_values = stored.map(|record| record.values.clone());
        let options = if previous_values
            .as_ref()
            .is_some_and(|previous| same_values(previous, &row.values))
        {
            Vec::new()
        } else {
            self.repository::<ProductVersionOption>()
                .find(ProductVersionOptionFilter::from_product_version(row.product_version_id))
                .await?
        };
        let mut siblings = self
            .repository::<ProductVariant>()
            .find(ProductVariantFilter::from_product_version(row.product_version_id))
            .await?;
        siblings.retain(|other| Some(other.id) != stored.map(|r| r.id));
        Ok(VariantContext {
            previous_values,
            options,
            siblings,
        })
    }

    async fn lock(&mut self, id: ProductVariantId) -> Result<ProductVariant, Error> {
        let (_, version) = self.repository::<ProductVariant>().parents_of(id).await?;
        self.repository::<ProductVersion>().lock_in(None, version).await?;
        sqlx::query("SELECT id FROM product_variants WHERE id = $1 FOR UPDATE")
            .bind(id)
            .fetch_optional(self.executor())
            .await?
            .ok_or(Error::NotFound)?;
        Ok(self.repository::<ProductVariant>().fetch_by_id(id).await?.data)
    }

    async fn insert(&mut self, row: Validated<ProductVariant>) -> Result<Record<ProductVariant>, Error> {
        let mut transaction = self.begin().await?;
        let row = Repository::<ProductVariant>::validate_row(&mut transaction, row.into_inner(), None).await?;
        let id = transaction
            .repository::<ProductVariant>()
            .insert_with_values(&row)
            .await?;

        transaction.commit().await?;

        Ok(Record {
            id,
            data: row.into_inner(),
        })
    }

    async fn update(
        &mut self,
        id: ProductVariantId,
        row: Validated<ProductVariant>,
    ) -> Result<(Record<ProductVariant>, Vec<String>), Error> {
        let mut transaction = self.begin().await?;
        let stored = Record {
            id,
            data: Repository::<ProductVariant>::lock(&mut transaction, id).await?,
        };

        if stored.product_version_id != row.product_version_id {
            return Err(Error::InvalidValue("the version of a variant cannot change".into()));
        }
        let row = Repository::<ProductVariant>::validate_row(&mut transaction, row.into_inner(), Some(&stored)).await?;
        sqlx::query(
            "UPDATE product_variants SET photo_file_id = $2, price = $3, length = $4, width = $5, height = $6, \
             weight = $7, archived = $8, sku = $9 WHERE id = $1",
        )
        .bind(id)
        .bind(row.photo_file_id)
        .bind(row.price)
        .bind(row.length)
        .bind(row.width)
        .bind(row.height)
        .bind(row.weight)
        .bind(row.archived)
        .bind(&row.sku)
        .execute(transaction.executor())
        .await?;

        if stored.values != row.values {
            transaction
                .repository::<ProductVariant>()
                .set_values(id, &row.values)
                .await?;
        }

        let removed_file_keys = if stored.photo_file_id == row.photo_file_id {
            Vec::new()
        } else {
            transaction
                .repository::<File>()
                .delete_unheld(stored.photo_file_id.as_slice())
                .await?
        };

        transaction.commit().await?;

        Ok((
            Record {
                id,
                data: row.into_inner(),
            },
            removed_file_keys,
        ))
    }

    /// Deletes the variant for good, with its recipe, and its photo unless something else holds it.
    async fn delete(&mut self, id: ProductVariantId) -> Result<(), Error> {
        let (product_id, product_version_id) = self.repository::<ProductVariant>().parents_of(id).await?;

        self.repository::<ProductVariant>()
            .delete_of(product_id, product_version_id, id)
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
        models::{
            NewProductVersion, NewProductVersionOption, NewReferentialEntry, Product, Referential, ReferentialEntry,
            ReferentialId,
        },
        testing::{assert_repository_contract, first_version, name, product, referential, store_environment},
    };

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn whole_row_writes_check_the_current_options_and_siblings(pool: PgPool) {
        let mut database = Database::from(pool);
        let colours = crate::testing::store_colours(&mut database).await;
        let id = ProductVariantId(colours.variants[0]);
        let original = database.repository::<ProductVariant>().fetch_by_id(id).await.unwrap();

        // A token obtained when no option required a value cannot bypass the current version's rules.
        let mut incomplete = original.data.clone();
        incomplete.values.clear();
        let candidate = incomplete.validate(&VariantContext::default()).unwrap();

        assert!(matches!(
            database.repository::<ProductVariant>().insert(&candidate).await,
            Err(Error::InvalidValue(_))
        ));
        assert!(matches!(
            database.repository::<ProductVariant>().update(id, candidate).await,
            Err(Error::InvalidValue(_))
        ));
        let sibling = database
            .repository::<ProductVariant>()
            .fetch_by_id(ProductVariantId(colours.variants[1]))
            .await
            .unwrap();
        let mut replacement = original.data.clone();
        replacement.sku = sibling.sku.clone();
        let candidate = replacement
            .validate(&VariantContext {
                previous_values: Some(original.values.clone()),
                ..Default::default()
            })
            .unwrap();
        assert!(matches!(
            database.repository::<ProductVariant>().update(id, candidate).await,
            Err(Error::UniqueViolation(UniqueViolationKind::Sku))
        ));
        assert_eq!(
            database.repository::<ProductVariant>().fetch_by_id(id).await.unwrap(),
            original
        );
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn reordered_historic_selections_are_preserved_in_updates_and_copies(pool: PgPool) {
        let mut database = Database::from(pool);
        let colours = crate::testing::store_colours(&mut database).await;
        let version = ProductVersionId(colours.product_version);
        let second_option = database
            .repository::<ProductVersionOption>()
            .insert(&(
                version,
                NewProductVersionOption {
                    referential_id: ReferentialId(colours.couleur),
                    name: None,
                    value_ids: vec![colours.values[3]],
                },
            ))
            .await
            .unwrap();
        let id = ProductVariantId(colours.variants[0]);
        let stored = database.repository::<ProductVariant>().fetch_by_id(id).await.unwrap();
        let mut values = stored.values.clone();
        values.push(ProductVariantValue {
            option_id: second_option.id,
            value_id: colours.values[3],
        });
        database
            .repository::<ProductVariant>()
            .patch(
                id,
                ProductVariantPatch {
                    values: Some(values.clone()),
                    ..Default::default()
                },
            )
            .await
            .unwrap();
        database
            .repository::<ProductVersionOption>()
            .insert(&(
                version,
                NewProductVersionOption {
                    referential_id: ReferentialId(colours.couleur),
                    name: None,
                    value_ids: vec![colours.values[2]],
                },
            ))
            .await
            .unwrap();

        values.reverse();
        assert!(matches!(
            database
                .repository::<ProductVariant>()
                .patch(
                    id,
                    ProductVariantPatch {
                        values: Some(vec![values[0], values[0]]),
                        ..Default::default()
                    },
                )
                .await,
            Err(Error::InvalidValue(_))
        ));
        assert!(matches!(
            database
                .repository::<ProductVariant>()
                .patch(
                    id,
                    ProductVariantPatch {
                        values: Some(values[..1].to_vec()),
                        ..Default::default()
                    },
                )
                .await,
            Err(Error::InvalidValue(_))
        ));
        let updated = database
            .repository::<ProductVariant>()
            .patch(
                id,
                ProductVariantPatch {
                    values: Some(values.clone()),
                    ..Default::default()
                },
            )
            .await
            .unwrap();
        values.reverse();
        assert_eq!(updated.values, values);

        let copied = database
            .repository::<ProductVersion>()
            .insert(&(
                ProductId(colours.product),
                NewProductVersion {
                    copy_variants: true,
                    ..Default::default()
                },
            ))
            .await
            .unwrap();
        let copied = database
            .repository::<ProductVariant>()
            .find(ProductVariantFilter::from_product_version(copied.id))
            .await
            .unwrap();
        let copied = copied.iter().find(|variant| variant.sku == updated.sku).unwrap();

        assert_eq!(
            copied.values.iter().map(|value| value.value_id).collect::<Vec<_>>(),
            values.iter().map(|value| value.value_id).collect::<Vec<_>>()
        );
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
            let sku = Sku::new(&format!("OND-LAM-DES-{code}")).unwrap();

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
