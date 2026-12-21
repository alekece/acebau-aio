//! A public selling price, entered with or without VAT.

use acebau_unit::{Decimal, Exact, Price};
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use crate::{
    Connection, Error,
    models::{ProductVariantError, Settings},
    types::{NonNegative, Percentage},
};

/// Supply one public price. Null clears it. Omit both to keep the existing or copied price.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Deserialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct PriceInput {
    /// Public price excluding VAT.
    #[cfg_attr(feature = "serde", serde(default, with = "::serde_with::rust::double_option"))]
    #[cfg_attr(feature = "utoipa", schema(nullable = true))]
    pub price: Option<Option<NonNegative<Price>>>,
    /// Public price including VAT at the current rate.
    #[cfg_attr(feature = "serde", serde(default, with = "::serde_with::rust::double_option"))]
    #[cfg_attr(feature = "utoipa", schema(nullable = true))]
    pub price_including_vat: Option<Option<NonNegative<Price>>>,
}

/// Both amounts of a variant's public price at the current VAT rate.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct PublicPrice {
    /// The public price excluding VAT.
    #[cfg_attr(feature = "utoipa", schema(required))]
    pub(crate) price: Option<Price>,
    /// The public price including VAT, absent if a rate increase puts it outside decimal range.
    #[cfg_attr(feature = "utoipa", schema(required))]
    pub(crate) price_including_vat: Option<Price>,
    #[cfg_attr(feature = "serde", serde(skip))]
    pub(super) amount: Option<NonNegative<Price>>,
    #[cfg_attr(feature = "serde", serde(skip))]
    pub(super) included_vat_rate: Option<Percentage>,
}

impl PriceInput {
    /// Both amounts at the current VAT rate, or none if neither field was given.
    /// Fails with [`Error::InvalidValue`] if both were given or the result exceeds decimal precision.
    pub async fn resolve(self, connection: &mut impl Connection) -> Result<Option<PublicPrice>, Error> {
        let (amount, includes_vat) = match (self.price, self.price_including_vat) {
            (None, None) => return Ok(None),
            (Some(_), Some(_)) => return Err(ProductVariantError::ConflictingPrices.into()),
            (Some(None), None) | (None, Some(None)) => return Ok(Some(PublicPrice::default())),
            (Some(Some(price)), None) => (price, false),
            (None, Some(Some(price))) => (price, true),
        };

        let rate = connection.singleton::<Settings>().fetch().await?.vat_rate;
        let price = PublicPrice::new(Some(amount), includes_vat.then_some(rate), rate)?;

        if price.price_including_vat.is_none() {
            return Err(ProductVariantError::PriceTooLarge.into());
        }

        Ok(Some(price))
    }
}

impl PublicPrice {
    pub(super) fn new(
        amount: Option<NonNegative<Price>>,
        included_vat_rate: Option<Percentage>,
        rate: Percentage,
    ) -> Result<Self, ProductVariantError> {
        let mut result = Self {
            amount,
            included_vat_rate,
            ..Self::default()
        };

        if let Some(net) = result.excluding_vat() {
            let gross = net.clone().scaled(Decimal::ONE + rate.value());

            result.price = Some(net.carried().map_err(|_| ProductVariantError::PriceTooLarge)?);
            result.price_including_vat = gross.carried().ok();
        }

        Ok(result)
    }

    /// The exact price excluding VAT, unchanged when VAT changes.
    #[expect(clippy::expect_used, reason = "a percentage is nonnegative")]
    pub fn excluding_vat(self) -> Option<Exact<Price>> {
        let amount = Exact::from(*self.amount?);

        Some(match self.included_vat_rate {
            None => amount,
            Some(rate) => amount
                .checked_divided_by(Decimal::ONE + rate.value())
                .expect("the divisor is at least one"),
        })
    }
}
