//! A public selling price, entered with or without VAT.

use acebau_unit::Price;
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
    pub(crate) price: Option<NonNegative<Price>>,
    /// The public price including VAT, absent if a rate increase puts it outside decimal range.
    #[cfg_attr(feature = "utoipa", schema(required))]
    pub(crate) price_including_vat: Option<Price>,
}

impl PriceInput {
    /// Both amounts at the current VAT rate, or none if neither field was given.
    /// Fails with [`Error::InvalidValue`] if both fields were given, either amount exceeds decimal range, or a
    /// positive price including VAT is too small to represent excluding VAT.
    pub async fn resolve(self, connection: &mut impl Connection) -> Result<Option<PublicPrice>, Error> {
        let amount = match (self.price, self.price_including_vat) {
            (None, None) => return Ok(None),
            (Some(_), Some(_)) => return Err(ProductVariantError::ConflictingPrices.into()),
            (Some(None), None) | (None, Some(None)) => return Ok(Some(PublicPrice::default())),
            (Some(Some(price)), None) | (None, Some(Some(price))) => price,
        };

        let rate = connection.singleton::<Settings>().fetch().await?.vat_rate;

        let net = if self.price_including_vat.is_some() {
            let price = amount
                .to_ht(rate.value())
                .map_err(|_| ProductVariantError::PriceTooLarge)?;

            if price.value().is_zero() && !amount.value().is_zero() {
                return Err(ProductVariantError::PriceTooLarge.into());
            }

            NonNegative::new(price).map_err(|_| ProductVariantError::PriceTooLarge)?
        } else {
            amount
        };

        let price = PublicPrice::new(Some(net), rate);

        if price.price_including_vat.is_none() {
            return Err(ProductVariantError::PriceTooLarge.into());
        }

        Ok(Some(price))
    }
}

impl PublicPrice {
    pub(super) fn new(price: Option<NonNegative<Price>>, rate: Percentage) -> Self {
        Self {
            price,
            price_including_vat: price.and_then(|net| net.to_ttc(rate.value()).ok()),
        }
    }
}
