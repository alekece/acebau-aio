//! What product variants sell for and the margins they leave, from their price and the manufacturing cost the
//! settings show.

use acebau_unit::{Exact, Price, Scalar};
#[cfg(feature = "serde")]
use serde::Serialize;

use crate::{
    Connection, Error, IsolationLevel, Record, View,
    models::{ProductVariant, ProductVariantId, ProductVersion, ProductVersionId, Settings},
    types::Percentage,
    views::{CostSplit, ProductVariantCost, ProductVariantCostFilter},
};

/// The share of a sale's price left once the manufacturing cost is paid: the price, less the cost, over the price.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct Margin {
    /// The share, up to 1, negative when the price does not cover the cost.
    pub rate: Scalar,
    /// Whether it is under the settings' target margin for its sales channel; none when the margin is a maximum at or
    /// above the target.
    #[cfg_attr(feature = "utoipa", schema(required = true))]
    pub under_target: Option<bool>,
}

/// What a variant sells for and the margins it leaves, excluding VAT.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct ProductVariantFigures {
    pub product_variant_id: ProductVariantId,
    /// Its selling price excluding VAT.
    #[cfg_attr(feature = "utoipa", schema(required = true))]
    pub price: Option<Price>,
    /// Its selling price including VAT.
    #[cfg_attr(feature = "utoipa", schema(required))]
    pub price_including_vat: Option<Price>,
    /// Its price over its version's reseller divider.
    #[cfg_attr(feature = "utoipa", schema(required = true))]
    pub reseller_price: Option<Price>,
    /// The manufacturing cost the settings show, split by what it pays for: its recipe lines that have a cost and its
    /// labour; none when too large to be calculated.
    #[cfg_attr(feature = "utoipa", schema(required = true))]
    pub manufacturing_cost: Option<CostSplit>,
    /// Whether each line of its recipe has a cost; when not, its manufacturing cost is a minimum and its margins are
    /// maximums.
    pub complete: bool,
    /// How many recipe lines have no cost.
    pub unpriced_lines: usize,
    /// The margin of a direct sale at its price; none without a manufacturing cost or a positive price.
    #[cfg_attr(feature = "utoipa", schema(required = true))]
    pub direct_margin: Option<Margin>,
    /// The margin of a sale to a reseller at its reseller price; none without a manufacturing cost or a positive price.
    #[cfg_attr(feature = "utoipa", schema(required = true))]
    pub reseller_margin: Option<Margin>,
}

/// Which variants' figures to find: every variant's, or only those of a version, of a variant, or both.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct ProductVariantFiguresFilter {
    /// Only variants of current versions.
    pub current: bool,
    /// Only the figures of the variant with this identifier.
    pub product_variant: Option<ProductVariantId>,
    /// Only the figures of the variants of the version with this identifier.
    pub product_version: Option<ProductVersionId>,
}

impl Margin {
    /// The margin a sale at `price` leaves over `cost`, compared with `target`, a maximum unless `cost` is `complete`;
    /// none at a price of 0.
    fn new(price: Exact<Price>, cost: Exact<Price>, complete: bool, target: Percentage) -> Option<Self> {
        let rate = (price.clone() - cost).checked_fraction_of(price).ok()?;
        let under_target = rate < Exact::from(*target);

        Some(Self {
            under_target: (complete || under_target).then_some(under_target),
            rate: rate.carried().ok()?,
        })
    }
}

impl ProductVariantFigures {
    /// The figures of `variant`, of `version`, whose manufacturing cost the settings show is `cost`, a minimum unless
    /// `complete`, its margins compared with the targets of `settings`.
    fn new(
        variant: &Record<ProductVariant>,
        version: &ProductVersion,
        cost: Option<CostSplit<Exact<Price>>>,
        unpriced_lines: usize,
        settings: &Settings,
    ) -> Self {
        let price = variant.public_price.price.map(|price| Exact::from(*price));
        let reseller_price = price.clone().map(|price| version.reseller_price(price));
        let complete = unpriced_lines == 0;

        let total = cost.as_ref().map(|cost| cost.total.clone());
        let margin = |price: Option<Exact<Price>>, target| Margin::new(price?, total.clone()?, complete, target);

        Self {
            product_variant_id: variant.id,
            price: variant.public_price.price.map(|price| *price),
            price_including_vat: variant.public_price.price_including_vat,
            direct_margin: margin(price, settings.direct_target_margin),
            reseller_margin: margin(reseller_price.clone(), settings.reseller_target_margin),
            reseller_price: reseller_price.and_then(|price| price.carried().ok()),
            manufacturing_cost: cost.and_then(|cost| cost.carried().ok()),
            complete,
            unpriced_lines,
        }
    }
}

impl ProductVariantFiguresFilter {
    /// The figures of the variant `product_variant_id`.
    pub fn from_product_variant(product_variant_id: ProductVariantId) -> Self {
        Self {
            product_variant: Some(product_variant_id),
            ..Self::default()
        }
    }

    /// The figures of the variants of the version `product_version_id`.
    pub fn from_product_version(product_version_id: ProductVersionId) -> Self {
        Self {
            product_version: Some(product_version_id),
            ..Self::default()
        }
    }
}

impl<C: Connection> View<ProductVariantFigures> for C {
    type Filter = ProductVariantFiguresFilter;

    /// The figures of the variants `filter` keeps, in the variants' order, from the manufacturing cost the settings
    /// show as [`ProductVariantCost`] calculates it, read from one snapshot so they agree. Fails with
    /// [`Error::IsolationLevel`] inside a transaction weaker than repeatable read.
    async fn find(&mut self, filter: ProductVariantFiguresFilter) -> Result<Vec<ProductVariantFigures>, Error> {
        let mut transaction = self.begin_with(IsolationLevel::RepeatableRead).await?;
        let settings = transaction.singleton::<Settings>().fetch().await?;

        let cost_filter = ProductVariantCostFilter {
            current: filter.current,
            product_variant: filter.product_variant,
            product_version: filter.product_version,
        };

        let (variants, basis) = transaction
            .view::<ProductVariantCost>()
            .costed_variants(cost_filter, &settings)
            .await?;

        let version_ids: Vec<ProductVersionId> = variants.iter().map(|variant| variant.product_version_id).collect();

        let versions = transaction
            .repository::<ProductVersion>()
            .fetch_many(&version_ids)
            .await?;

        transaction.commit().await?;

        Ok(variants
            .iter()
            .filter_map(|variant| {
                let version = versions
                    .iter()
                    .find(|version| version.id == variant.product_version_id)?;

                Some(ProductVariantFigures::new(
                    variant,
                    version,
                    basis.cost_split(variant, settings.shown_cost),
                    basis.unpriced_lines(variant),
                    &settings,
                ))
            })
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use acebau_unit::Decimal;
    use rust_decimal::dec;

    use super::*;

    fn margin(price: Decimal, cost: Decimal, complete: bool, target: Decimal) -> Option<Margin> {
        Margin::new(
            Exact::from(Price::from_euros(price)),
            Exact::from(Price::from_euros(cost)),
            complete,
            Percentage::new(Scalar::from_number(target)).unwrap(),
        )
    }

    #[test]
    fn a_margin_is_the_price_less_the_cost_over_the_price_and_warns_under_its_target() {
        assert_eq!(
            margin(dec!(120), dec!(30), true, dec!(0.7)),
            Some(Margin {
                rate: Scalar::from_number(dec!(0.75)),
                under_target: Some(false),
            })
        );
        assert_eq!(
            margin(dec!(100), dec!(30), true, dec!(0.7)).map(|margin| margin.under_target),
            Some(Some(false)),
            "a margin at its target is not under it"
        );
        assert_eq!(
            margin(dec!(30), dec!(10), true, dec!(0.7)),
            Some(Margin {
                rate: Scalar::from_number(dec!(0.6666666667)),
                under_target: Some(true),
            })
        );
        assert_eq!(
            margin(dec!(10), dec!(15), true, dec!(0)),
            Some(Margin {
                rate: Scalar::from_number(dec!(-0.5)),
                under_target: Some(true),
            }),
            "a price under the cost leaves a negative margin"
        );
        assert_eq!(margin(dec!(0), dec!(15), true, dec!(0.7)), None);
    }

    #[test]
    fn a_margin_over_a_minimum_cost_warns_only_when_under_its_target() {
        assert_eq!(
            margin(dec!(30), dec!(10), false, dec!(0.7)),
            Some(Margin {
                rate: Scalar::from_number(dec!(0.6666666667)),
                under_target: Some(true),
            })
        );

        for price in [dec!(100), dec!(120)] {
            assert_eq!(
                margin(price, dec!(30), false, dec!(0.7)).map(|margin| margin.under_target),
                Some(None),
                "a maximum at or above its target does not tell"
            );
        }
    }
}
