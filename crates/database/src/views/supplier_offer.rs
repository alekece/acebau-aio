//! The offers of suppliers with the items they sell.

use crate::{
    Connection, Error, Record, View,
    models::{Offer, SupplierId},
    types::NonBlank,
};

/// An offer with the name of the item it sells: a material's name, or a filament's brand, kind and colour.
///
/// It is a view because the name is derived from either kind of item, and the offers are ordered by it.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct SupplierOffer {
    #[sqlx(flatten)]
    pub offer: Record<Offer>,
    pub item_name: NonBlank,
}

/// Which offers to find: every one, or only those of a supplier.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct SupplierOfferFilter {
    pub supplier_id: Option<SupplierId>,
}

impl<C: Connection> View<SupplierOffer> for C {
    type Filter = SupplierOfferFilter;

    /// The offers `filter` keeps, by item name, then from the oldest.
    async fn find(&mut self, filter: SupplierOfferFilter) -> Result<Vec<SupplierOffer>, Error> {
        let offers = sqlx::query_as(
            "SELECT offers.*, \
             coalesce(materials.name, concat_ws(' ', filaments.brand, kinds.name, colours.name)) AS item_name \
             FROM offers \
             LEFT JOIN materials ON materials.id = offers.material_id \
             LEFT JOIN filaments ON filaments.id = offers.filament_id \
             LEFT JOIN referential_entries kinds ON kinds.id = filaments.kind_id \
             LEFT JOIN referential_entries colours ON colours.id = filaments.colour_id \
             WHERE $1::bigint IS NULL OR offers.supplier_id = $1 \
             ORDER BY item_name, offers.id",
        )
        .bind(filter.supplier_id)
        .fetch_all(self.executor())
        .await?;

        Ok(offers)
    }
}

#[cfg(test)]
mod tests {
    use rust_decimal::dec;
    use sqlx::PgPool;

    use super::*;
    use crate::{
        Database, Entity, Executor,
        models::{FilamentId, MaterialId, OfferItem},
        testing::{assert_view_contract, name, offer, store_offer_dependencies},
    };

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn follows_the_view_contract(pool: PgPool) {
        let mut database = Database::from(pool);

        store_offer_dependencies(&mut database).await;
        sqlx::raw_sql(
            "INSERT INTO suppliers (name) VALUES ('Allshop'); \
             INSERT INTO materials (name, unit) VALUES ('Ampoule', 'piece'); \
             INSERT INTO referentials (name, shape) VALUES ('Tint', 'colour'); \
             INSERT INTO referential_entries (referential_id, shape, position, name, code) \
             SELECT id, shape, 1, 'Café', 'CA' FROM referentials WHERE name = 'Tint'; \
             INSERT INTO filaments (brand, kind_id, colour_id) \
             SELECT 'Extrudo', kinds.id, colours.id FROM referential_entries AS kinds, referential_entries AS colours \
             WHERE kinds.builtin = 'filament_kind' AND kinds.name = 'PLA Matte' AND colours.name = 'Café'",
        )
        .execute(database.executor())
        .await
        .unwrap();

        let allshop = SupplierId(2);
        let cable = offer(dec!(12.90), dec!(10));
        let bulb = Offer {
            item: OfferItem::Material(MaterialId(2)),
            supplier_id: allshop,
            ..offer(dec!(3), dec!(1))
        };
        let spool = Offer {
            item: OfferItem::Filament(FilamentId(1)),
            supplier_id: allshop,
            ..offer(dec!(16.99), dec!(1000))
        };
        let mut ids = Vec::new();

        for data in [&cable, &spool, &bulb] {
            let validated = data.clone().validate(&Default::default()).unwrap();

            ids.push(database.repository::<Offer>().insert(&validated).await.unwrap().id);
        }

        let listed = |index: usize, data: &Offer, item_name: &str| SupplierOffer {
            offer: Record {
                id: ids[index],
                data: data.clone(),
            },
            item_name: name(item_name),
        };
        let all = [
            listed(2, &bulb, "Ampoule"),
            listed(0, &cable, "Câble textile"),
            listed(1, &spool, "Extrudo PLA Matte Café"),
        ];
        let filter = SupplierOfferFilter {
            supplier_id: Some(allshop),
        };

        assert_view_contract(&mut database, &all, filter, &[all[0].clone(), all[2].clone()]).await;
    }
}
