//! The price history of offers.

use acebau_unit::{Price, Scalar};
#[cfg(feature = "serde")]
use serde::Serialize;
use time::Date;

use crate::{
    Connection, Error, View,
    models::{FilamentId, OfferId},
    types::{NonNegative, Positive},
};

/// A lot price and quantity per lot an offer has had, from the day it took them.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct OfferPrice {
    pub offer_id: OfferId,
    pub changed_on: Date,
    pub lot_price: NonNegative<Price>,
    #[cfg_attr(feature = "utoipa", schema(value_type = Positive<Scalar>))]
    pub quantity_per_lot: Positive<Scalar>,
}

/// Which price history entries to find: every one, or only those of an offer, of the offers of a filament, or both.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct OfferPriceFilter {
    pub offer_id: Option<OfferId>,
    pub filament_id: Option<FilamentId>,
}

impl<C: Connection> View<OfferPrice> for C {
    type Filter = OfferPriceFilter;

    /// The price history entries `filter` keeps, by offer, oldest first.
    async fn find(&mut self, filter: OfferPriceFilter) -> Result<Vec<OfferPrice>, Error> {
        let prices = sqlx::query_as(
            "SELECT offer_id, changed_on, lot_price, quantity_per_lot FROM offer_prices \
             WHERE ($1::bigint IS NULL OR offer_id = $1) \
             AND ($2::bigint IS NULL OR offer_id IN (SELECT id FROM offers WHERE filament_id = $2)) \
             ORDER BY offer_id, id",
        )
        .bind(filter.offer_id)
        .bind(filter.filament_id)
        .fetch_all(self.executor())
        .await?;

        Ok(prices)
    }
}

#[cfg(test)]
mod tests {
    use rust_decimal::dec;
    use sqlx::PgPool;
    use time::OffsetDateTime;

    use super::*;
    use crate::{
        Database, Entity, Executor,
        models::{Offer, OfferItem, OfferPatch},
        testing::{assert_view_contract, offer, store_offers},
    };

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn follows_the_view_contract(pool: PgPool) {
        let mut database = Database::from(pool);
        let offers = [offer(dec!(15), dec!(10)), offer(dec!(10), dec!(10))];
        let ids = store_offers(&mut database, &offers).await;
        let offer_id = ids[1];
        let new_price = NonNegative::new(Price::from_euros(12)).unwrap();

        database
            .repository::<Offer>()
            .patch(
                offer_id,
                OfferPatch {
                    lot_price: Some(new_price),
                    ..Default::default()
                },
            )
            .await
            .unwrap();

        // Give the prices the same day so their order depends on when they were recorded.
        let changed_on = OffsetDateTime::UNIX_EPOCH.date();

        sqlx::query("UPDATE offer_prices SET changed_on = $1")
            .bind(changed_on)
            .execute(database.executor())
            .await
            .unwrap();

        let [first, second] = [0, 1].map(|index| OfferPrice {
            offer_id: ids[index],
            changed_on,
            lot_price: offers[index].lot_price,
            quantity_per_lot: offers[index].quantity_per_lot,
        });

        let latest = OfferPrice {
            lot_price: new_price,
            ..second.clone()
        };

        let prices = [first, second, latest];

        let filter = OfferPriceFilter {
            offer_id: Some(offer_id),
            ..OfferPriceFilter::default()
        };

        assert_view_contract(&mut database, &prices, filter, &prices[1..]).await;
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn finds_the_prices_of_the_offers_of_a_filament(pool: PgPool) {
        let mut database = Database::from(pool);
        let material_offer = offer(dec!(15), dec!(10));

        let [material_offer_id] = store_offers(&mut database, std::slice::from_ref(&material_offer)).await[..] else {
            unreachable!()
        };

        let filament_offer = Offer {
            item: OfferItem::Filament(FilamentId(1)),
            spools_per_pack: Some(Positive::new(1).unwrap()),
            ..offer(dec!(20), dec!(1000))
        };

        sqlx::raw_sql("INSERT INTO filaments (brand, colour, shade) VALUES ('Printwell', 'Grey', '#cccccc')")
            .execute(database.executor())
            .await
            .unwrap();

        let filament_offer_id = database
            .repository::<Offer>()
            .insert(&filament_offer.clone().validate(&Default::default()).unwrap())
            .await
            .unwrap()
            .id;

        let changed_on = OffsetDateTime::UNIX_EPOCH.date();

        sqlx::query("UPDATE offer_prices SET changed_on = $1")
            .bind(changed_on)
            .execute(database.executor())
            .await
            .unwrap();

        let price = |offer_id, offer: &Offer| OfferPrice {
            offer_id,
            changed_on,
            lot_price: offer.lot_price,
            quantity_per_lot: offer.quantity_per_lot,
        };

        let prices = [
            price(material_offer_id, &material_offer),
            price(filament_offer_id, &filament_offer),
        ];

        let filter = OfferPriceFilter {
            filament_id: Some(FilamentId(1)),
            ..OfferPriceFilter::default()
        };

        assert_view_contract(&mut database, &prices, filter, &prices[1..]).await;
    }
}
