//! The variants of product versions, each a combination of the version's options with its SKU, and their PostgreSQL
//! storage.

use std::{
    collections::{HashMap, HashSet},
    num::NonZeroUsize,
};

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
    Connection, Entity, Error, Executor, Handle, Identity, ReadOnlyRepository, Record, Repository, SqlCompat,
    handle::AsRepository,
    models::{
        File, FileId, ProductId, ProductVersion, ProductVersionId, ProductVersionOption, ProductVersionOptionFilter,
        ProductVersionOptionId, RecipeLine, ReferentialEntryId, Settings,
    },
    types::{Code, NonBlank, NonNegative, Positive, SkuPart, SkuPattern},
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
pub struct ProductVariant {
    /// The version it is a variant of; it never changes.
    pub product_version_id: ProductVersionId,
    /// Its values, one per option of its version, in the order of the options. An option has none when it was given
    /// values after the variant; deleting a value deletes the variants taking it.
    pub values: Vec<ProductVariantValue>,
    /// Its SKU, unique within its version: made at creation from the settings' SKU pattern and the codes of its
    /// product and its values, and kept when they change.
    pub sku: NonBlank,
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
}

/// The fields of a variant to change; a field left out keeps its value, and `null` removes the photo, gives the
/// variant its version's price or clears a packed dimension. Its SKU is kept.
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
}

/// The SKU a variant's values make now, compared with the SKU it keeps.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(
    feature = "serde",
    derive(Serialize),
    serde(tag = "status", rename_all = "snake_case")
)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub enum MadeSku {
    /// They make the SKU the variant has.
    Current,
    /// They make another SKU, which no other variant of the version has: regenerating gives it to the variant.
    Free { sku: NonBlank },
    /// They make another SKU, which another variant of the version has.
    Taken { sku: NonBlank },
    /// They make none: an option of the version lacks its value, or the pattern makes a blank SKU.
    None,
}

/// A preview of the SKU that adding a variant with some values to a version would give, from the settings' pattern;
/// nothing is stored. `ValuesTaken` means adding would fail, because another variant of the version has these values.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(
    feature = "serde",
    derive(Serialize),
    serde(tag = "status", rename_all = "snake_case")
)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub enum SkuPreview {
    /// They make this SKU, which no variant of the version has: adding the variant gives it.
    Free { sku: NonBlank },
    /// They make a SKU another variant of the version has: adding the variant gives this one, the SKU they make
    /// followed by the smallest number from 2 that keeps it unique.
    Numbered { sku: NonBlank },
    /// They make this SKU, but another variant of the version takes these values: adding the variant fails.
    ValuesTaken { sku: NonBlank },
    /// They make none: an option of the version lacks its value, or the pattern makes a blank SKU.
    None,
}

/// Which pattern makes the SKU a variant's values make: the settings' one, or another one to preview it.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Deserialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::IntoParams), into_params(parameter_in = Query))]
pub struct MadeSkuQuery {
    /// The pattern to make the SKU from instead of the settings' one.
    pub pattern: Option<SkuPattern>,
}

/// Which variants of product versions to find: every one, or only those of a version, taking a value of an option,
/// taking a value, or several of these.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Deserialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::IntoParams), into_params(parameter_in = Query))]
pub struct ProductVariantFilter {
    /// Only the variants of the version with this identifier.
    #[cfg_attr(feature = "serde", serde(skip))]
    pub product_version: Option<ProductVersionId>,
    /// Only the variants taking a value of the option with this identifier.
    pub option: Option<ProductVersionOptionId>,
    /// Only the variants taking the value with this identifier.
    pub value: Option<ReferentialEntryId>,
}

/// The codes a SKU is made of: those of a product's collection, category and name, and those of a variant's values
/// in the order of the options.
#[derive(Debug, Clone, PartialEq, Eq)]
struct SkuCodes {
    collection: Option<Code>,
    category: Option<Code>,
    name: Option<Code>,
    values: Vec<Code>,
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

impl SkuCodes {
    /// The SKU `pattern` makes from these codes, the options being the codes of the values joined by dashes; none
    /// when it is blank.
    fn sku(&self, pattern: &SkuPattern) -> Option<NonBlank> {
        let code_text = |code: &Option<Code>| code.as_ref().map(Code::to_string).unwrap_or_default();

        let sku = pattern.fill(|part| match part {
            SkuPart::Collection => code_text(&self.collection),
            SkuPart::Category => code_text(&self.category),
            SkuPart::Name => code_text(&self.name),
            SkuPart::Options => self.values.iter().map(Code::to_string).collect::<Vec<_>>().join("-"),
        });

        NonBlank::new(&sku).ok()
    }
}

impl Identity for ProductVariant {
    type Id = ProductVariantId;
}

impl Entity for ProductVariant {
    type New = (ProductVersionId, NewProductVariant);
    type Patch = ProductVariantPatch;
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
    }

    /// `values` in the order of `options`, the options of a version. Fails with
    /// [`ProductVariantError::InvalidValues`] unless they give one value of each option that uses values, among those
    /// it uses, and nothing else.
    fn order_values(
        values: &[ProductVariantValue],
        options: &[Record<ProductVersionOption>],
    ) -> Result<Vec<ProductVariantValue>, ProductVariantError> {
        let ordered = options
            .iter()
            .filter(|option| !option.value_ids.is_empty())
            .map(|option| {
                let mut given = values.iter().filter(|value| value.option_id == option.id);

                match (given.next(), given.next()) {
                    (Some(value), None) if option.value_ids.contains(&value.value_id) => Ok(*value),
                    _ => Err(ProductVariantError::InvalidValues),
                }
            })
            .collect::<Result<Vec<_>, _>>()?;

        if ordered.len() != values.len() {
            return Err(ProductVariantError::InvalidValues);
        }

        Ok(ordered)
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
    /// Locks the version `product_version_id` of the product `product_id`, or of any product without it, until the
    /// transaction ends, so its variants change one at a time. Fails with [`Error::NotFound`] when there is no such
    /// version.
    async fn lock_version(
        mut self,
        product_id: Option<ProductId>,
        product_version_id: ProductVersionId,
    ) -> Result<(), Error> {
        let _locked: ProductVersionId = sqlx::query_scalar(
            "SELECT id FROM product_versions WHERE id = $1 AND ($2::bigint IS NULL OR product_id = $2) FOR UPDATE",
        )
        .bind(product_version_id)
        .bind(product_id)
        .fetch_optional(self.executor())
        .await?
        .ok_or(Error::NotFound)?;

        Ok(())
    }

    /// `values` checked for a variant of the version `product_version_id` and in the order of its options. Fails with
    /// [`ProductVariantError::InvalidValues`] as [`ProductVariant::order_values`] does, and with
    /// [`Error::UniqueViolation`] when another variant of the version than `variant_id` takes them.
    async fn check_values(
        mut self,
        product_version_id: ProductVersionId,
        variant_id: Option<ProductVariantId>,
        values: &[ProductVariantValue],
    ) -> Result<Vec<ProductVariantValue>, Error> {
        let options = self
            .repository::<ProductVersionOption>()
            .find(ProductVersionOptionFilter::from_product_version(product_version_id))
            .await?;

        let ordered = ProductVariant::order_values(values, &options)?;

        if self
            .repository::<ProductVariant>()
            .values_taken(product_version_id, variant_id, &ordered)
            .await?
        {
            return Err(Error::UniqueViolation {
                constraint: "product_variants_values_key".to_owned(),
            });
        }

        Ok(ordered)
    }

    /// Whether a variant of the version `product_version_id` other than `variant_id` takes the values `values`.
    async fn values_taken(
        mut self,
        product_version_id: ProductVersionId,
        variant_id: Option<ProductVariantId>,
        values: &[ProductVariantValue],
    ) -> Result<bool, Error> {
        let given: HashSet<_> = values.iter().collect();

        let variants = self
            .repository::<ProductVariant>()
            .find(ProductVariantFilter::from_product_version(product_version_id))
            .await?;

        Ok(variants
            .iter()
            .any(|variant| Some(variant.id) != variant_id && variant.values.iter().collect::<HashSet<_>>() == given))
    }

    /// The SKU `pattern` makes from the values `values`, in the order of the options, for a variant of the version
    /// `product_version_id`; none when it is blank or a value no longer exists.
    async fn make_sku(
        mut self,
        product_version_id: ProductVersionId,
        values: &[ProductVariantValue],
        pattern: &SkuPattern,
    ) -> Result<Option<NonBlank>, Error> {
        let (collection, category, name) = sqlx::query_as(
            "SELECT collection.code, category.code, products.code FROM product_versions \
             JOIN products ON products.id = product_versions.product_id \
             JOIN referential_entries AS collection ON collection.id = products.collection_id \
             JOIN referential_entries AS category ON category.id = products.category_id \
             WHERE product_versions.id = $1",
        )
        .bind(product_version_id)
        .fetch_one(self.executor())
        .await?;

        let value_ids: Vec<ReferentialEntryId> = values.iter().map(|value| value.value_id).collect();

        let values = sqlx::query_scalar(
            "SELECT entries.code FROM unnest($1::bigint[]) WITH ORDINALITY AS given (id, position) \
             JOIN referential_entries AS entries ON entries.id = given.id ORDER BY given.position",
        )
        .bind(&value_ids)
        .fetch_all(self.executor())
        .await?;

        if values.len() < value_ids.len() {
            return Ok(None);
        }

        let codes = SkuCodes {
            collection,
            category,
            name,
            values,
        };

        Ok(codes.sku(pattern))
    }

    /// `sku`, followed by the smallest number from 2 that no other variant of the version `product_version_id` has
    /// with it when one already has it.
    async fn number_sku(mut self, product_version_id: ProductVersionId, sku: NonBlank) -> Result<NonBlank, Error> {
        let taken_skus: HashSet<NonBlank> =
            sqlx::query_scalar("SELECT sku FROM product_variants WHERE product_version_id = $1")
                .bind(product_version_id)
                .fetch_all(self.executor())
                .await?
                .into_iter()
                .collect();

        if !taken_skus.contains(&sku) {
            return Ok(sku);
        }

        let numbered_sku = (2u64..)
            .filter_map(|number| NonBlank::new(&format!("{sku}-{number}")).ok())
            .find(|candidate| !taken_skus.contains(candidate))
            .unwrap_or(sku);

        Ok(numbered_sku)
    }

    /// The SKU `pattern` makes from the values of `variant` now; none when an option of its version lacks its value or
    /// the SKU is blank.
    async fn made_sku(mut self, variant: &ProductVariant, pattern: &SkuPattern) -> Result<Option<NonBlank>, Error> {
        let options = self
            .repository::<ProductVersionOption>()
            .find(ProductVersionOptionFilter::from_product_version(
                variant.product_version_id,
            ))
            .await?;

        let Ok(values) = ProductVariant::order_values(&variant.values, &options) else {
            return Ok(None);
        };

        self.repository::<ProductVariant>()
            .make_sku(variant.product_version_id, &values, pattern)
            .await
    }

    /// Stores `variant` with its values and returns its identifier. Fails with [`Error::UniqueViolation`] when another
    /// variant of its version has its SKU, and with [`Error::ForeignKeyViolation`] when its photo does not exist.
    async fn store(mut self, variant: &ProductVariant) -> Result<ProductVariantId, Error> {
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

    /// The SKU the values of the variant `id` of the version `product_version_id` of the product `product_id` make
    /// now, from the pattern `query` gives or else the settings' one. Fails with [`Error::NotFound`] when the product
    /// has no such version or the version no such variant.
    pub async fn made_sku_of(
        mut self,
        product_id: ProductId,
        product_version_id: ProductVersionId,
        id: ProductVariantId,
        query: MadeSkuQuery,
    ) -> Result<MadeSku, Error> {
        let mut transaction = self.begin().await?;

        let variant = transaction
            .repository::<ProductVariant>()
            .fetch_of(product_id, product_version_id, id)
            .await?
            .data;

        let pattern = match query.pattern {
            Some(pattern) => pattern,
            None => transaction.singleton::<Settings>().fetch().await?.sku_pattern,
        };

        let made_sku = match transaction
            .repository::<ProductVariant>()
            .made_sku(&variant, &pattern)
            .await?
        {
            None => MadeSku::None,
            Some(sku) if sku == variant.sku => MadeSku::Current,
            Some(sku) => {
                let sku_is_taken: bool = sqlx::query_scalar(
                    "SELECT EXISTS (SELECT FROM product_variants WHERE product_version_id = $1 AND sku = $2)",
                )
                .bind(product_version_id)
                .bind(&sku)
                .fetch_one(transaction.executor())
                .await?;

                if sku_is_taken {
                    MadeSku::Taken { sku }
                } else {
                    MadeSku::Free { sku }
                }
            }
        };

        transaction.commit().await?;

        Ok(made_sku)
    }

    /// The SKU the values `values` make from the settings' pattern for a variant to add to the version
    /// `product_version_id` of the product `product_id`, and the SKU adding it gives; nothing is stored. Fails with
    /// [`Error::NotFound`] when the product has no such version, and with [`ProductVariantError::InvalidValues`] when
    /// a value is not among those its option uses or two values are of the same option.
    pub async fn preview_sku(
        mut self,
        product_id: ProductId,
        product_version_id: ProductVersionId,
        values: &[ProductVariantValue],
    ) -> Result<SkuPreview, Error> {
        let mut transaction = self.begin().await?;

        transaction
            .repository::<ProductVersion>()
            .fetch_of(product_id, product_version_id)
            .await?;

        let options = transaction
            .repository::<ProductVersionOption>()
            .find(ProductVersionOptionFilter::from_product_version(product_version_id))
            .await?;

        let (given, missing): (Vec<_>, Vec<_>) = options
            .into_iter()
            .filter(|option| !option.value_ids.is_empty())
            .partition(|option| values.iter().any(|value| value.option_id == option.id));

        let values = ProductVariant::order_values(values, &given)?;
        let pattern = transaction.singleton::<Settings>().fetch().await?.sku_pattern;

        let sku = if missing.is_empty() {
            transaction
                .repository::<ProductVariant>()
                .make_sku(product_version_id, &values, &pattern)
                .await?
        } else {
            None
        };

        let sku_preview = match sku {
            None => SkuPreview::None,
            Some(sku) => {
                if transaction
                    .repository::<ProductVariant>()
                    .values_taken(product_version_id, None, &values)
                    .await?
                {
                    SkuPreview::ValuesTaken { sku }
                } else {
                    let numbered_sku = transaction
                        .repository::<ProductVariant>()
                        .number_sku(product_version_id, sku.clone())
                        .await?;

                    if numbered_sku == sku {
                        SkuPreview::Free { sku }
                    } else {
                        SkuPreview::Numbered { sku: numbered_sku }
                    }
                }
            }
        };

        transaction.commit().await?;

        Ok(sku_preview)
    }

    /// Gives the variant `id` of the version `product_version_id` of the product `product_id` the SKU its values make
    /// now from the settings' pattern; a variant already having it stays as it is. Fails with [`Error::NotFound`] when
    /// the product has no such version or the version no such variant, with [`ProductVariantError::NoSku`] when its
    /// values make no SKU, and with [`Error::UniqueViolation`] when another variant of the version has that SKU.
    pub async fn regenerate_sku_of(
        mut self,
        product_id: ProductId,
        product_version_id: ProductVersionId,
        id: ProductVariantId,
    ) -> Result<Record<ProductVariant>, Error> {
        let mut transaction = self.begin().await?;

        transaction
            .repository::<ProductVariant>()
            .lock_version(Some(product_id), product_version_id)
            .await?;

        let mut variant = transaction
            .repository::<ProductVariant>()
            .fetch_of(product_id, product_version_id, id)
            .await?;

        let pattern = transaction.singleton::<Settings>().fetch().await?.sku_pattern;

        let sku = transaction
            .repository::<ProductVariant>()
            .made_sku(&variant, &pattern)
            .await?
            .ok_or(ProductVariantError::NoSku)?;

        if sku != variant.sku {
            sqlx::query("UPDATE product_variants SET sku = $2 WHERE id = $1")
                .bind(id)
                .bind(&sku)
                .execute(transaction.executor())
                .await?;

            variant.data.sku = sku;
        }

        transaction.commit().await?;

        Ok(variant)
    }

    /// Adds to the version `product_version_id` of the product `product_id` a copy of its variant `id`, as `copy`
    /// describes, with the SKU its values make. Fails with [`Error::NotFound`] when the product has no such version or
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
            .await?
            .data;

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
    /// [`Repository::update`] does and returns the storage keys of the files it removes. Fails with
    /// [`Error::NotFound`] when the product has no such version or the version no such variant.
    /// After the outermost transaction commits, check which keys are still kept before discarding contents.
    pub async fn update_of(
        mut self,
        product_id: ProductId,
        product_version_id: ProductVersionId,
        id: ProductVariantId,
        patch: ProductVariantPatch,
    ) -> Result<(Record<ProductVariant>, Vec<String>), Error> {
        let mut transaction = self.begin().await?;

        transaction
            .repository::<ProductVariant>()
            .lock_version(Some(product_id), product_version_id)
            .await?;

        let stored = transaction
            .repository::<ProductVariant>()
            .fetch_of(product_id, product_version_id, id)
            .await?
            .data;

        let values = match &patch.values {
            Some(values) => {
                transaction
                    .repository::<ProductVariant>()
                    .check_values(product_version_id, Some(id), values)
                    .await?
            }
            None => stored.values,
        };

        let variant = ProductVariant {
            product_version_id,
            values,
            sku: stored.sku,
            photo_file_id: patch.photo_file_id.unwrap_or(stored.photo_file_id),
            price: patch.price.unwrap_or(stored.price),
            length: patch.length.unwrap_or(stored.length),
            width: patch.width.unwrap_or(stored.width),
            height: patch.height.unwrap_or(stored.height),
            weight: patch.weight.unwrap_or(stored.weight),
            archived: patch.archived.unwrap_or(stored.archived),
        };

        sqlx::query(
            "UPDATE product_variants SET photo_file_id = $2, price = $3, length = $4, width = $5, height = $6, \
             weight = $7, archived = $8 WHERE id = $1",
        )
        .bind(id)
        .bind(variant.photo_file_id)
        .bind(variant.price)
        .bind(variant.length)
        .bind(variant.width)
        .bind(variant.height)
        .bind(variant.weight)
        .bind(variant.archived)
        .execute(transaction.executor())
        .await?;

        if patch.values.is_some() {
            transaction
                .repository::<ProductVariant>()
                .set_values(id, &variant.values)
                .await?;
        }

        let removed_file_keys = if stored.photo_file_id == variant.photo_file_id {
            Vec::new()
        } else {
            transaction
                .repository::<File>()
                .delete_unheld(stored.photo_file_id.as_slice())
                .await?
        };

        transaction.commit().await?;

        Ok((Record { id, data: variant }, removed_file_keys))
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

impl<C: Connection> Repository<ProductVariant> for C {
    /// Adds a variant to the version, with the SKU the settings' pattern makes from its values, followed by the
    /// smallest number from 2 that keeps it unique within the version when another variant already has it. Fails with
    /// [`Error::NotFound`] when the version does not exist, with [`Error::InvalidValue`] when its values are not one of
    /// each option of the version that uses values, among those it uses, or make no SKU, with
    /// [`Error::UniqueViolation`] when another variant of the version takes its values, and with
    /// [`Error::ForeignKeyViolation`] when its photo or the variant whose recipe it starts from does not exist.
    async fn insert(
        &mut self,
        (product_version_id, new): &(ProductVersionId, NewProductVariant),
    ) -> Result<Record<ProductVariant>, Error> {
        let mut transaction = self.begin().await?;

        transaction
            .repository::<ProductVariant>()
            .lock_version(None, *product_version_id)
            .await?;

        let values = transaction
            .repository::<ProductVariant>()
            .check_values(*product_version_id, None, &new.values)
            .await?;

        let pattern = transaction.singleton::<Settings>().fetch().await?.sku_pattern;

        let sku = transaction
            .repository::<ProductVariant>()
            .make_sku(*product_version_id, &values, &pattern)
            .await?
            .ok_or(ProductVariantError::NoSku)?;

        let sku = transaction
            .repository::<ProductVariant>()
            .number_sku(*product_version_id, sku)
            .await?;

        let variant = ProductVariant {
            product_version_id: *product_version_id,
            values,
            sku,
            photo_file_id: new.photo_file_id,
            price: new.price,
            length: new.length,
            width: new.width,
            height: new.height,
            weight: new.weight,
            archived: false,
        };

        let id = transaction.repository::<ProductVariant>().store(&variant).await?;

        if let Some(source_id) = new.copy_recipe_from {
            transaction
                .repository::<ProductVariant>()
                .ensure_exists(source_id)
                .await
                .map_err(|error| match error {
                    Error::NotFound => Error::ForeignKeyViolation {
                        constraint: "product_variants_copy_recipe_from_fkey".to_owned(),
                    },
                    error => error,
                })?;

            transaction.repository::<RecipeLine>().copy_all(source_id, id).await?;
        }

        transaction.commit().await?;

        Ok(Record { id, data: variant })
    }

    /// Changes the variant as [`Repository::update`] does, keeping its SKU and deleting the photo it gives up unless
    /// something else holds it. Fails as [`Repository::insert`] does, except that its SKU is kept.
    async fn update(
        &mut self,
        id: ProductVariantId,
        patch: ProductVariantPatch,
    ) -> Result<Record<ProductVariant>, Error> {
        let (product_id, product_version_id) = self.repository::<ProductVariant>().parents_of(id).await?;

        let (variant, _) = self
            .repository::<ProductVariant>()
            .update_of(product_id, product_version_id, id, patch)
            .await?;

        Ok(variant)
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
        testing::{assert_repository_contract, name, product, referential},
    };

    fn code(text: &str) -> Code {
        Code::new(text).unwrap()
    }

    #[test]
    fn a_sku_joins_the_codes_of_its_parts_leaving_out_the_empty_ones() {
        let codes = SkuCodes {
            collection: Some(code("OND")),
            category: Some(code("LAM")),
            name: None,
            values: vec![code("L"), code("CA")],
        };

        assert_eq!(
            codes.sku(&SkuPattern::default()),
            Some(NonBlank::new("OND-LAM-L-CA").unwrap())
        );

        let named = SkuCodes {
            name: Some(code("MIR")),
            values: Vec::new(),
            ..codes
        };

        assert_eq!(
            named.sku(&SkuPattern::default()),
            Some(NonBlank::new("OND-LAM-MIR").unwrap())
        );

        let empty = SkuCodes {
            collection: None,
            category: None,
            name: None,
            values: Vec::new(),
        };

        assert_eq!(empty.sku(&SkuPattern::default()), None);
    }

    #[test]
    fn a_variant_takes_one_used_value_of_each_option_with_values() {
        let option = |id, value_ids: &[i64]| Record {
            id: ProductVersionOptionId(id),
            data: ProductVersionOption {
                product_version_id: ProductVersionId(1),
                referential_id: ReferentialId(1),
                name: None,
                value_ids: value_ids.iter().copied().map(ReferentialEntryId::new).collect(),
            },
        };
        let value = |option_id, value_id| ProductVariantValue {
            option_id: ProductVersionOptionId(option_id),
            value_id: ReferentialEntryId::new(value_id),
        };
        let options = [option(1, &[10, 11]), option(2, &[]), option(3, &[30])];

        assert_eq!(
            ProductVariant::order_values(&[value(3, 30), value(1, 11)], &options),
            Ok(vec![value(1, 11), value(3, 30)]),
            "values follow the options, and an option without values takes none"
        );

        for values in [
            vec![value(1, 11)],
            vec![value(1, 11), value(1, 10), value(3, 30)],
            vec![value(1, 30), value(3, 30)],
            vec![value(1, 11), value(2, 11), value(3, 30)],
            vec![value(1, 11), value(3, 30), value(4, 40)],
        ] {
            assert_eq!(
                ProductVariant::order_values(&values, &options),
                Err(ProductVariantError::InvalidValues),
                "{values:?}"
            );
        }
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn follows_the_repository_contract(pool: PgPool) {
        let mut database = Database::from(pool);
        let desk = database.repository::<Product>().insert(&product("Desk")).await.unwrap();

        let version = database
            .repository::<ProductVersion>()
            .insert(&(
                desk.id,
                NewProductVersion {
                    price: Some(NonNegative::new(Price::new(50)).unwrap()),
                    ..Default::default()
                },
            ))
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
                .insert(&NewReferentialEntry {
                    referential_id: couleur.id,
                    name: name(label),
                    code: None,
                    shade: None,
                })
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
                    },
                ),
                ProductVariant {
                    product_version_id: version.id,
                    values,
                    sku: NonBlank::new(&format!("OND-LAM-DES-{code}")).unwrap(),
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
                weight: Some(Some(Positive::new(Mass::new(1200)).unwrap())),
                ..Default::default()
            },
            |row| row.weight = Some(Positive::new(Mass::new(1200)).unwrap()),
            |row| &row.sku,
        )
        .await;
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn values_that_no_longer_exist_make_no_sku(pool: PgPool) {
        let mut database = Database::from(pool);
        let desk = database.repository::<Product>().insert(&product("Desk")).await.unwrap();

        let version = database
            .repository::<ProductVersion>()
            .insert(&(
                desk.id,
                NewProductVersion {
                    price: Some(NonNegative::new(Price::new(50)).unwrap()),
                    ..Default::default()
                },
            ))
            .await
            .unwrap();

        let couleur = database
            .repository::<Referential>()
            .insert(&referential("Couleur"))
            .await
            .unwrap();

        let colour = database
            .repository::<ReferentialEntry>()
            .insert(&NewReferentialEntry {
                referential_id: couleur.id,
                name: name("Café"),
                code: Some(code("CA")),
                shade: None,
            })
            .await
            .unwrap();

        let option_id = ProductVersionOptionId(1);
        let existing = ProductVariantValue {
            option_id,
            value_id: colour.id,
        };
        let missing = ProductVariantValue {
            option_id,
            value_id: ReferentialEntryId::new(*colour.id + 1000),
        };

        let sku = database
            .repository::<ProductVariant>()
            .make_sku(version.id, &[existing], &SkuPattern::default())
            .await
            .unwrap();
        let none = database
            .repository::<ProductVariant>()
            .make_sku(version.id, &[existing, missing], &SkuPattern::default())
            .await
            .unwrap();

        assert_eq!(sku.map(|sku| sku.to_string()), Some("OND-LAM-DES-CA".to_owned()));
        assert_eq!(none, None);
    }
}
