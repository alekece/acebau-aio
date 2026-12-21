//! What the variants of product versions sell for and the margins they leave, each variant's and their span.

use std::collections::HashMap;

use acebau_unit::Price;
#[cfg(feature = "serde")]
use serde::Serialize;

use crate::{
    Connection, Error, Expanded, IsolationLevel, Record, View,
    models::{Product, ProductVariant, ProductVariantFilter, ProductVariantId, ProductVersion, ProductVersionId},
    views::{Margin, ProductVariantFigures, ProductVariantFiguresFilter},
};

/// The lowest and the highest of several values.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct Span<T> {
    pub lowest: T,
    pub highest: T,
}

/// What the variants of a product version sell for and the margins they leave, excluding VAT, each variant's and
/// their span, and what their labour costs. A span leaves out the archived variants.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct ProductVersionFigures {
    pub product_version_id: ProductVersionId,
    /// How many active variants have no selling price.
    pub unpriced_variants: usize,
    /// How many recipe lines of active variants have no cost.
    pub unpriced_lines: usize,
    /// How many active variants contribute to the figures.
    pub active_variants: usize,
    /// The version's labour time at the labour rate of its environment; none when too large to be calculated.
    #[cfg_attr(feature = "utoipa", schema(required = true))]
    pub labour_cost: Option<Price>,
    /// The figures of each variant, the active ones then the archived ones, each by SKU.
    pub variants: Vec<ProductVariantFigures>,
    /// None without an active priced variant.
    #[cfg_attr(feature = "utoipa", schema(required = true))]
    pub price: Option<Span<Price>>,
    /// Public prices including VAT, absent without an active priced variant or if any amount exceeds decimal range.
    #[cfg_attr(feature = "utoipa", schema(required))]
    pub price_including_vat: Option<Span<Price>>,
    /// Reseller prices, absent without an active priced variant or if any amount exceeds decimal range.
    #[cfg_attr(feature = "utoipa", schema(required = true))]
    pub reseller_price: Option<Span<Price>>,
    /// The span of the manufacturing costs the settings show; none without an active variant that has one.
    #[cfg_attr(feature = "utoipa", schema(required = true))]
    pub manufacturing_cost: Option<Span<Price>>,
    /// None without an active variant that has one.
    #[cfg_attr(feature = "utoipa", schema(required = true))]
    pub direct_margin: Option<Span<Margin>>,
    /// None without an active variant that has one.
    #[cfg_attr(feature = "utoipa", schema(required = true))]
    pub reseller_margin: Option<Span<Margin>>,
    /// Whether each active variant's recipe lines all have a cost; when not, the span of the manufacturing costs counts
    /// some as minimums and the spans of the margins some as maximums.
    pub complete: bool,
}

/// Which versions' figures to find: every version's, or only those of a version, of the current version of each
/// product, or both.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct ProductVersionFiguresFilter {
    /// Only the figures of the version with this identifier.
    pub product_version: Option<ProductVersionId>,
    /// Only the figures of the current version of each product.
    pub current: bool,
}

impl<T: Copy + Ord> Span<T> {
    /// The span of `values`; none without any.
    fn new(values: impl IntoIterator<Item = T>) -> Option<Self> {
        values.into_iter().fold(None, |span, value| {
            Some(match span {
                None => Self {
                    lowest: value,
                    highest: value,
                },
                Some(Self { lowest, highest }) => Self {
                    lowest: lowest.min(value),
                    highest: highest.max(value),
                },
            })
        })
    }
}

impl ProductVersionFigures {
    /// The figures of the version `version`, whose variants are `variants`, each with its figures.
    fn new(
        version: &Record<Expanded<ProductVersion>>,
        variants: Vec<(&Record<ProductVariant>, ProductVariantFigures)>,
    ) -> Self {
        let active: Vec<&ProductVariantFigures> = variants
            .iter()
            .filter(|(variant, _)| !variant.archived)
            .map(|(_, figures)| figures)
            .collect();

        Self {
            product_version_id: version.id,
            unpriced_variants: active.iter().filter(|figures| figures.price.is_none()).count(),
            active_variants: active.len(),
            unpriced_lines: active.iter().map(|figures| figures.unpriced_lines).sum(),
            labour_cost: version.labour_cost().carried().ok(),
            price: Span::new(active.iter().filter_map(|figures| figures.price)),
            price_including_vat: Self::derived_price_span(&active, |figures| figures.price_including_vat),
            reseller_price: Self::derived_price_span(&active, |figures| figures.reseller_price),
            manufacturing_cost: Span::new(
                active
                    .iter()
                    .filter_map(|figures| Some(figures.manufacturing_cost?.total)),
            ),
            direct_margin: Span::new(active.iter().filter_map(|figures| figures.direct_margin)),
            reseller_margin: Span::new(active.iter().filter_map(|figures| figures.reseller_margin)),
            complete: active.iter().all(|figures| figures.complete),
            variants: variants.into_iter().map(|(_, figures)| figures).collect(),
        }
    }

    /// The span of a derived price, absent if any active priced variant lacks that price.
    fn derived_price_span(
        active: &[&ProductVariantFigures],
        price: impl Fn(&ProductVariantFigures) -> Option<Price>,
    ) -> Option<Span<Price>> {
        if active
            .iter()
            .any(|figures| figures.price.is_some() && price(figures).is_none())
        {
            return None;
        }

        Span::new(active.iter().filter_map(|figures| price(figures)))
    }
}

impl ProductVersionFiguresFilter {
    /// The figures of the version `product_version_id`.
    pub fn from_product_version(product_version_id: ProductVersionId) -> Self {
        Self {
            product_version: Some(product_version_id),
            ..Self::default()
        }
    }

    /// The figures of the current version of each product.
    pub fn current() -> Self {
        Self {
            current: true,
            ..Self::default()
        }
    }
}

impl<C: Connection> View<ProductVersionFigures> for C {
    type Filter = ProductVersionFiguresFilter;

    /// The figures of the versions `filter` keeps, in the versions' order, each variant's as
    /// [`ProductVariantFigures`] tells them, read from one snapshot so they agree. Fails with
    /// [`Error::IsolationLevel`] inside a transaction weaker than repeatable read.
    async fn find(&mut self, filter: ProductVersionFiguresFilter) -> Result<Vec<ProductVersionFigures>, Error> {
        let mut transaction = self.begin_with(IsolationLevel::RepeatableRead).await?;

        let versions = if filter.current {
            let ids: Vec<_> = transaction
                .repository::<Product>()
                .fetch_all()
                .await?
                .into_iter()
                .filter_map(|product| product.current_version_id)
                .filter(|id| filter.product_version.is_none_or(|selected| selected == *id))
                .collect();
            transaction
                .repository::<ProductVersion>()
                .expand()
                .fetch_many(&ids)
                .await?
        } else if let Some(id) = filter.product_version {
            transaction
                .repository::<ProductVersion>()
                .expand()
                .fetch_many(&[id])
                .await?
        } else {
            transaction.repository::<ProductVersion>().expand().fetch_all().await?
        };

        let variants = transaction
            .repository::<ProductVariant>()
            .find(ProductVariantFilter {
                current: filter.current,
                product_version: filter.product_version,
                ..ProductVariantFilter::default()
            })
            .await?;

        let mut figures_by_variant: HashMap<ProductVariantId, ProductVariantFigures> = transaction
            .view::<ProductVariantFigures>()
            .find(ProductVariantFiguresFilter {
                current: filter.current,
                product_version: filter.product_version,
                ..ProductVariantFiguresFilter::default()
            })
            .await?
            .into_iter()
            .map(|figures| (figures.product_variant_id, figures))
            .collect();

        transaction.commit().await?;

        let mut variants_by_version: HashMap<ProductVersionId, Vec<(&Record<ProductVariant>, ProductVariantFigures)>> =
            HashMap::new();

        for variant in &variants {
            if let Some(figures) = figures_by_variant.remove(&variant.id) {
                variants_by_version
                    .entry(variant.product_version_id)
                    .or_default()
                    .push((variant, figures));
            }
        }

        Ok(versions
            .iter()
            .map(|version| {
                ProductVersionFigures::new(version, variants_by_version.remove(&version.id).unwrap_or_default())
            })
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use sqlx::PgPool;

    use super::*;
    use crate::{
        Database,
        models::{EnvironmentId, NewProductVariant, ProductId},
        testing::{first_version, product, store_environment},
        types::Sku,
    };

    /// Adds to `product` a version made in the environment `environment_id`, which becomes its current one, with one
    /// variant, and gives their identifiers.
    async fn add_version(
        database: &mut Database,
        product_id: ProductId,
        environment_id: EnvironmentId,
    ) -> (ProductVersionId, ProductVariantId) {
        let version = database
            .repository::<ProductVersion>()
            .insert(&(product_id, first_version(environment_id)))
            .await
            .unwrap();

        let variant = database
            .repository::<ProductVariant>()
            .insert(&(
                version.id,
                NewProductVariant {
                    values: Vec::new(),
                    photo_file_id: None,
                    public_price: Default::default(),
                    length: None,
                    width: None,
                    height: None,
                    weight: None,
                    copy_recipe_from: None,
                    sku: Some(Sku::new("DESK").unwrap()),
                },
            ))
            .await
            .unwrap();

        (version.id, variant.id)
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn finds_the_figures_of_every_version_of_a_version_or_of_the_current_versions(pool: PgPool) {
        let mut database = Database::from(pool);
        let lamp = database.repository::<Product>().insert(&product("Lamp")).await.unwrap();
        let desk = database.repository::<Product>().insert(&product("Desk")).await.unwrap();
        let workshop = store_environment(&mut database, "Workshop").await;
        let first_lamp = add_version(&mut database, lamp.id, workshop).await;
        let second_lamp = add_version(&mut database, lamp.id, workshop).await;
        let first_desk = add_version(&mut database, desk.id, workshop).await;

        let mut found = async |filter| {
            database
                .view::<ProductVersionFigures>()
                .find(filter)
                .await
                .unwrap()
                .into_iter()
                .map(|figures| {
                    let variant_ids: Vec<_> = figures
                        .variants
                        .iter()
                        .map(|variant| variant.product_variant_id)
                        .collect();

                    (figures.product_version_id, variant_ids)
                })
                .collect::<Vec<_>>()
        };

        let listed = |(version_id, variant_id)| (version_id, vec![variant_id]);

        assert_eq!(
            found(ProductVersionFiguresFilter::default()).await,
            [listed(first_lamp), listed(second_lamp), listed(first_desk)]
        );
        assert_eq!(
            found(ProductVersionFiguresFilter::from_product_version(first_lamp.0)).await,
            [listed(first_lamp)]
        );
        assert_eq!(
            found(ProductVersionFiguresFilter::current()).await,
            [listed(second_lamp), listed(first_desk)]
        );
    }

    #[test]
    fn a_span_holds_the_lowest_and_the_highest_value() {
        assert_eq!(Span::new([3, 1, 2]), Some(Span { lowest: 1, highest: 3 }));
        assert_eq!(Span::new([2]), Some(Span { lowest: 2, highest: 2 }));
        assert_eq!(Span::<i32>::new([]), None);
    }
}
