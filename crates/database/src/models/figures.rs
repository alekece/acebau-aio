//! What product variants sell for and the margins they leave, from their price and the manufacturing cost the
//! settings show.

use acebau_unit::{Exact, Price, Scalar};
#[cfg(feature = "serde")]
use serde::Serialize;

use crate::{
    Connection, Error, Handle, Record,
    handle::AsRepository,
    models::{
        CostSplit, ProductId, ProductVariant, ProductVariantFilter, ProductVariantId, ProductVersion, ProductVersionId,
        RecipeLine, RecipeLineFilter, Settings,
    },
    types::Percentage,
};

/// The share of a sale's price left once the manufacturing cost is paid: the price, less the cost, over the price.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct Margin {
    /// The share, up to 1, negative when the price does not cover the cost.
    pub rate: Scalar,
    /// Whether it is under the settings' target margin for its sales channel.
    pub under_target: bool,
}

/// The lowest and the highest of several values.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct Span<T> {
    pub lowest: T,
    pub highest: T,
}

/// What a variant sells for and the margins it leaves, excluding VAT.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct VariantFigures {
    pub product_variant_id: ProductVariantId,
    /// Its price, its version's when it has none of its own.
    pub price: Price,
    /// Its price over its version's reseller divider.
    pub reseller_price: Price,
    /// The manufacturing cost the settings show, split by what it pays for; none until each line of its recipe and
    /// its labour have a cost, or when too large to be calculated.
    #[cfg_attr(feature = "utoipa", schema(required = true))]
    pub manufacturing_cost: Option<CostSplit>,
    /// The margin of a direct sale at its price; none without a manufacturing cost or at a price of 0.
    #[cfg_attr(feature = "utoipa", schema(required = true))]
    pub direct_margin: Option<Margin>,
    /// The margin of a sale to a reseller at its reseller price; none without a manufacturing cost or at a price of 0.
    #[cfg_attr(feature = "utoipa", schema(required = true))]
    pub reseller_margin: Option<Margin>,
}

/// What the variants of a product version sell for and the margins they leave, excluding VAT, each variant's and
/// their span. A span leaves out the archived variants, and the variants without the figure.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct VersionFigures {
    /// The figures of each variant, the active ones then the archived ones, each by SKU.
    pub variants: Vec<VariantFigures>,
    /// None without an active variant.
    #[cfg_attr(feature = "utoipa", schema(required = true))]
    pub price: Option<Span<Price>>,
    /// None without an active variant.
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
}

impl Margin {
    /// The margin a sale at `price` leaves over `cost`, compared with `target`; none at a price of 0.
    fn new(price: Exact<Price>, cost: Exact<Price>, target: Percentage) -> Option<Self> {
        let rate = (price.clone() - cost).checked_fraction_of(price).ok()?;

        Some(Self {
            under_target: rate < Exact::from(*target),
            rate: rate.carried().ok()?,
        })
    }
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

impl VariantFigures {
    /// The figures of `variant`, of `version`, whose manufacturing cost the settings show is `cost`, its margins
    /// compared with the targets of `settings`.
    #[expect(
        clippy::expect_used,
        reason = "a price divided by a divider of at least 1 is a smaller decimal"
    )]
    fn new(
        variant: &Record<ProductVariant>,
        version: &ProductVersion,
        cost: Option<CostSplit<Exact<Price>>>,
        settings: &Settings,
    ) -> Self {
        let price = *variant.price.unwrap_or(version.price);

        let reseller_price = Exact::from(price)
            .checked_divided_by(*version.reseller_divider)
            .expect("a reseller divider is at least 1");

        let total = cost.as_ref().map(|cost| cost.total.clone());
        let margin = |price: Exact<Price>, target| Margin::new(price, total.clone()?, target);

        Self {
            product_variant_id: variant.id,
            price,
            direct_margin: margin(Exact::from(price), settings.direct_target_margin),
            reseller_margin: margin(reseller_price.clone(), settings.reseller_target_margin),
            reseller_price: reseller_price.carried().expect("a reseller price is at most its price"),
            manufacturing_cost: cost.and_then(|cost| cost.carried().ok()),
        }
    }
}

impl<C: Connection> Handle<'_, C, ProductVariant, AsRepository> {
    /// What the variant `id` of the version `product_version_id` of the product `product_id` sells for and the margins
    /// it leaves, from the manufacturing cost the settings show, as [`Self::manufacturing_cost`] calculates it. Read
    /// it in one repeatable-read transaction so its figures agree. Fails with [`Error::NotFound`] when the product has
    /// no such version or the version no such variant.
    pub async fn figures(
        mut self,
        product_id: ProductId,
        product_version_id: ProductVersionId,
        id: ProductVariantId,
    ) -> Result<VariantFigures, Error> {
        let variant = self
            .repository::<ProductVariant>()
            .fetch_of(product_id, product_version_id, id)
            .await?;
        let version = self
            .repository::<ProductVersion>()
            .fetch_by_id(product_version_id)
            .await?;
        let settings = self.singleton::<Settings>().fetch().await?;
        let lines = self
            .repository::<RecipeLine>()
            .find(RecipeLineFilter::from_product_variant(id))
            .await?;
        let basis = self
            .repository::<ProductVersion>()
            .cost_basis(&version, &settings, &lines)
            .await?;

        Ok(VariantFigures::new(
            &variant,
            &version,
            basis.cost_split(&lines, settings.shown_cost),
            &settings,
        ))
    }
}

impl<C: Connection> Handle<'_, C, ProductVersion, AsRepository> {
    /// What the variants of the version `id` of the product `product_id` sell for and the margins they leave, each
    /// as a variant's figures tell, with their span. Read it in one repeatable-read transaction so its
    /// figures agree. Fails with [`Error::NotFound`] when the product has no such version.
    pub async fn figures(mut self, product_id: ProductId, id: ProductVersionId) -> Result<VersionFigures, Error> {
        let version = self.repository::<ProductVersion>().fetch_of(product_id, id).await?;
        let settings = self.singleton::<Settings>().fetch().await?;
        let variants = self
            .repository::<ProductVariant>()
            .find(ProductVariantFilter::from_product_version(id))
            .await?;
        let lines = self
            .repository::<RecipeLine>()
            .find(RecipeLineFilter::from_product_version(id))
            .await?;
        let basis = self
            .repository::<ProductVersion>()
            .cost_basis(&version, &settings, &lines)
            .await?;

        let figures: Vec<VariantFigures> = variants
            .iter()
            .map(|variant| {
                let recipe: Vec<Record<RecipeLine>> = lines
                    .iter()
                    .filter(|line| line.product_variant_id == variant.id)
                    .cloned()
                    .collect();

                VariantFigures::new(
                    variant,
                    &version,
                    basis.cost_split(&recipe, settings.shown_cost),
                    &settings,
                )
            })
            .collect();

        let active: Vec<&VariantFigures> = variants
            .iter()
            .zip(&figures)
            .filter(|(variant, _)| !variant.archived)
            .map(|(_, figures)| figures)
            .collect();

        Ok(VersionFigures {
            price: Span::new(active.iter().map(|figures| figures.price)),
            reseller_price: Span::new(active.iter().map(|figures| figures.reseller_price)),
            manufacturing_cost: Span::new(
                active
                    .iter()
                    .filter_map(|figures| Some(figures.manufacturing_cost?.total)),
            ),
            direct_margin: Span::new(active.iter().filter_map(|figures| figures.direct_margin)),
            reseller_margin: Span::new(active.iter().filter_map(|figures| figures.reseller_margin)),
            variants: figures,
        })
    }
}

#[cfg(test)]
mod tests {
    use acebau_unit::Decimal;
    use rust_decimal::dec;

    use super::*;

    fn margin(price: Decimal, cost: Decimal, target: Decimal) -> Option<Margin> {
        Margin::new(
            Exact::from(Price::new(price)),
            Exact::from(Price::new(cost)),
            Percentage::new(Scalar::new(target)).unwrap(),
        )
    }

    #[test]
    fn a_margin_is_the_price_less_the_cost_over_the_price_and_warns_under_its_target() {
        assert_eq!(
            margin(dec!(120), dec!(30), dec!(0.7)),
            Some(Margin {
                rate: Scalar::new(dec!(0.75)),
                under_target: false,
            })
        );
        assert_eq!(
            margin(dec!(100), dec!(30), dec!(0.7)).map(|margin| margin.under_target),
            Some(false),
            "a margin at its target is not under it"
        );
        assert_eq!(
            margin(dec!(30), dec!(10), dec!(0.7)),
            Some(Margin {
                rate: Scalar::new(dec!(0.6666666667)),
                under_target: true,
            })
        );
        assert_eq!(
            margin(dec!(10), dec!(15), dec!(0)),
            Some(Margin {
                rate: Scalar::new(dec!(-0.5)),
                under_target: true,
            }),
            "a price under the cost leaves a negative margin"
        );
        assert_eq!(margin(dec!(0), dec!(15), dec!(0.7)), None);
    }

    #[test]
    fn a_span_holds_the_lowest_and_the_highest_value() {
        assert_eq!(Span::new([3, 1, 2]), Some(Span { lowest: 1, highest: 3 }));
        assert_eq!(Span::new([2]), Some(Span { lowest: 2, highest: 2 }));
        assert_eq!(Span::<i32>::new([]), None);
    }
}
