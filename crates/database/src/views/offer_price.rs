//! The price history of offers.

use acebau_unit::{Decimal, Price};
use time::Date;

use crate::{
    Connection, Error, View,
    models::OfferId,
    types::{NonNegative, Positive},
};

/// A lot price and quantity per lot an offer has had, from the day it took them.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct OfferPrice {
    pub offer_id: OfferId,
    pub changed_on: Date,
    pub lot_price: NonNegative<Price>,
    pub quantity_per_lot: Positive<Decimal>,
}

/// Which price history entries to find: every one, or only those of an offer.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct OfferPriceFilter {
    pub offer_id: Option<OfferId>,
}

impl<C: Connection> View<OfferPrice> for C {
    type Filter = OfferPriceFilter;

    /// The price history entries `filter` keeps, by offer, oldest first.
    async fn find(&mut self, filter: OfferPriceFilter) -> Result<Vec<OfferPrice>, Error> {
        let prices = sqlx::query_as(
            "SELECT offer_id, changed_on, lot_price, quantity_per_lot FROM offer_prices \
             WHERE $1::bigint IS NULL OR offer_id = $1 ORDER BY offer_id, id",
        )
        .bind(filter.offer_id)
        .fetch_all(self.executor())
        .await?;

        Ok(prices)
    }
}
