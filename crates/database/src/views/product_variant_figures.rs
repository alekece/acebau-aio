//! What product variants sell for and the margins they leave, from their price and the manufacturing cost the
//! settings show.

use std::cmp::Ordering;

use acebau_unit::{Decimal, Exact, Price, Scalar};
#[cfg(feature = "serde")]
use serde::Serialize;

use crate::{
    Connection, Error, IsolationLevel, Record, View,
    models::{ProductVariant, ProductVariantId, ProductVersion, ProductVersionId, ResellerDivider, Settings},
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

/// The margin target requiring the higher public price before rounding.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize), serde(rename_all = "snake_case"))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub enum BindingTarget {
    Direct,
    Reseller,
    Both,
}

/// The lowest positive public price excluding VAT meeting both margin targets, or why none is available.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(
    feature = "serde",
    derive(Serialize),
    serde(tag = "status", rename_all = "snake_case")
)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub enum SuggestedPrice {
    Available {
        price: Price,
        binding_target: BindingTarget,
        /// Current public price excluding VAT less the suggestion. Absent without a price or outside decimal range.
        #[cfg_attr(feature = "utoipa", schema(required))]
        delta: Option<Price>,
    },
    MissingCost,
    Unattainable,
    TooLarge,
}

impl SuggestedPrice {
    pub(crate) fn new(
        cost: Exact<Price>,
        divider: ResellerDivider,
        settings: &Settings,
        current: Option<Price>,
    ) -> Self {
        let threshold = |cost: Exact<Price>, target: Percentage| cost.checked_divided_by(Decimal::ONE - target.value());

        let (price, binding_target) = if cost == Exact::from(Price::default()) {
            // A zero price has no margin. At one cent both margins are 100%.
            (Price::from_euros(Decimal::new(1, 2)), BindingTarget::Both)
        } else {
            let Ok(direct) = threshold(cost.clone(), settings.direct_target_margin) else {
                return Self::Unattainable;
            };

            let Ok(reseller) = threshold(cost.scaled(*divider), settings.reseller_target_margin) else {
                return Self::Unattainable;
            };

            let binding = match direct.cmp(&reseller) {
                Ordering::Less => BindingTarget::Reseller,
                Ordering::Equal => BindingTarget::Both,
                Ordering::Greater => BindingTarget::Direct,
            };

            let Ok(price) = direct.max(reseller).ceil_to_cent() else {
                return Self::TooLarge;
            };

            (price, binding)
        };

        let delta = current.and_then(|amount| (Exact::from(amount) - Exact::from(price)).carried().ok());

        Self::Available {
            price,
            binding_target,
            delta,
        }
    }
}

/// What a variant sells for and the margins it leaves, excluding VAT.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct ProductVariantFigures {
    pub product_variant_id: ProductVariantId,
    pub suggested_price: SuggestedPrice,
    /// Its selling price excluding VAT.
    #[cfg_attr(feature = "utoipa", schema(required = true))]
    pub price: Option<Price>,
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
    #[expect(
        clippy::expect_used,
        reason = "a price divided by a divider of at least 1 is a smaller decimal"
    )]
    fn new(
        variant: &Record<ProductVariant>,
        version: &ProductVersion,
        cost: Option<CostSplit<Exact<Price>>>,
        unpriced_lines: usize,
        settings: &Settings,
    ) -> Self {
        let price = variant.price.map(|price| *price);
        let reseller_price = price.map(|price| version.reseller_price(price));
        let complete = unpriced_lines == 0;

        let total = cost.as_ref().map(|cost| cost.total.clone());
        let margin = |price: Option<Exact<Price>>, target| Margin::new(price?, total.clone()?, complete, target);

        Self {
            product_variant_id: variant.id,
            suggested_price: match &total {
                Some(cost) if complete => SuggestedPrice::new(cost.clone(), version.reseller_divider, settings, price),
                Some(_) => SuggestedPrice::MissingCost,
                None => SuggestedPrice::TooLarge,
            },
            price,
            direct_margin: margin(price.map(Exact::from), settings.direct_target_margin),
            reseller_margin: margin(reseller_price.clone(), settings.reseller_target_margin),
            reseller_price: reseller_price.map(|price| price.carried().expect("a reseller price is at most its price")),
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

    #[test]
    fn suggested_price_is_the_first_cent_meeting_both_targets() {
        let percentage = |value| Percentage::new(Scalar::from_number(value)).unwrap();
        let divider = ResellerDivider::new(dec!(2)).unwrap();

        for (direct, reseller, binding, expected) in [
            (dec!(0.7), dec!(0.2), BindingTarget::Direct, dec!(3.34)),
            (dec!(0.1), dec!(0.4), BindingTarget::Reseller, dec!(3.34)),
            (dec!(0.75), dec!(0.5), BindingTarget::Both, dec!(4)),
            (dec!(0.75001), dec!(0.50001), BindingTarget::Direct, dec!(4.01)),
        ] {
            let settings = Settings {
                direct_target_margin: percentage(direct),
                reseller_target_margin: percentage(reseller),
                ..Settings::default()
            };

            let cost = Exact::from(Price::from_euros(1));

            assert_eq!(
                SuggestedPrice::new(cost.clone(), divider, &settings, None),
                SuggestedPrice::Available {
                    price: Price::from_euros(expected),
                    binding_target: binding,
                    delta: None,
                }
            );

            let meets_targets = |amount| {
                let price = Exact::from(Price::from_euros(amount));
                let reseller_price = price.clone().checked_divided_by(*divider).unwrap();

                Margin::new(price, cost.clone(), true, settings.direct_target_margin)
                    .unwrap()
                    .under_target
                    == Some(false)
                    && Margin::new(reseller_price, cost.clone(), true, settings.reseller_target_margin)
                        .unwrap()
                        .under_target
                        == Some(false)
            };

            assert!(meets_targets(expected));
            assert!(!meets_targets(expected - dec!(0.01)));
        }
    }

    #[test]
    fn a_full_margin_is_only_possible_without_costs() {
        let full = Percentage::new(Scalar::from_number(1)).unwrap();

        for settings in [
            Settings {
                direct_target_margin: full,
                ..Settings::default()
            },
            Settings {
                reseller_target_margin: full,
                ..Settings::default()
            },
        ] {
            let suggest = |cost| {
                SuggestedPrice::new(
                    Exact::from(Price::from_euros(cost)),
                    ResellerDivider::DEFAULT,
                    &settings,
                    None,
                )
            };

            assert_eq!(suggest(1), SuggestedPrice::Unattainable, "{settings:?}");
            assert_eq!(
                suggest(0),
                SuggestedPrice::Available {
                    price: Price::from_euros(dec!(0.01)),
                    binding_target: BindingTarget::Both,
                    delta: None
                },
                "{settings:?}"
            );
        }
    }

    #[test]
    fn a_suggested_price_beyond_a_decimal_is_too_large() {
        let settings = Settings {
            direct_target_margin: Percentage::new(Scalar::from_number(dec!(0.5))).unwrap(),
            ..Settings::default()
        };

        assert_eq!(
            SuggestedPrice::new(
                Exact::from(Price::from_euros(Decimal::MAX)),
                ResellerDivider::DEFAULT,
                &settings,
                Some(Price::from_euros(1)),
            ),
            SuggestedPrice::TooLarge
        );
    }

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
