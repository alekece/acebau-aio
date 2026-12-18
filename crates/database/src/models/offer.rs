//! Offers, their price history and their PostgreSQL storage.

use std::{cmp::Ordering, num::NonZeroUsize};

use acebau_unit::{Decimal, Exact, InexactError, Mass, Price, PricePerMass, Scalar};
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, Row, postgres::PgRow};
use struct_patch::Patch;
use thiserror::Error;

use crate::{
    Apply, ChildOf, Connection, Entity, Error, Executor, Identity, ReadOnlyRepository, Record, Repository, SqlCompat,
    Transaction, Validated,
    models::{FilamentId, MaterialId, SupplierId},
    types::{NonBlank, NonNegative, Positive, WebAddress},
};

/// The identifier of an offer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, sqlx::Type)]
#[sqlx(transparent)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(transparent))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct OfferId(pub i64);

/// Why an offer breaks a rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum OfferError {
    /// The item offered comes only in lots of a fixed quantity, which the offer's quantity per lot is not.
    #[error("the item offered does not come in lots of this quantity")]
    InvalidQuantityPerLot,
    /// The offer is of a filament, whose brand is its own and not the offer's.
    #[error("a filament offer has no brand of its own")]
    FilamentOfferHasBrand,
}

/// The item an offer sells.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OfferItem {
    Material(MaterialId),
    Filament(FilamentId),
}

/// Where to buy a material or a filament and at what price, excluding VAT.
#[derive(Debug, Clone, PartialEq, Eq, Patch, sqlx::FromRow)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
#[patch(attribute(cfg_attr(
    feature = "serde",
    serde_with::apply(
        Option<Option<_>> => #[serde(default, with = "::serde_with::rust::double_option")],
        Option<SupplierId> => #[serde(default, deserialize_with = "::serde_with::rust::unwrap_or_skip::deserialize")],
        Option<NonNegative<_>> => #[serde(default, deserialize_with = "::serde_with::rust::unwrap_or_skip::deserialize")],
        Option<Positive<_>> => #[serde(default, deserialize_with = "::serde_with::rust::unwrap_or_skip::deserialize")],
    )
)))]
#[patch(attribute(cfg_attr(
    feature = "utoipa",
    serde_with::apply(
        Option<Option<_>> => #[schema(nullable = true)],
        Option<SupplierId> => #[schema(nullable = false)],
        Option<NonNegative<_>> => #[schema(nullable = false)],
        Option<Positive<_>> => #[schema(nullable = false)],
    )
)))]
#[patch(attribute(derive(Debug, Default, PartialEq)))]
#[patch(attribute(cfg_attr(feature = "serde", derive(Deserialize))))]
#[patch(attribute(cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))))]
pub struct Offer {
    /// The item offered; it never changes.
    #[patch(skip)]
    #[sqlx(flatten)]
    #[cfg_attr(feature = "serde", serde(skip))]
    pub item: OfferItem,
    pub supplier_id: SupplierId,
    pub brand: Option<NonBlank>,
    /// The address of its page on the supplier's website.
    pub link: Option<WebAddress>,
    /// The price of one lot.
    pub lot_price: NonNegative<Price>,
    /// How much of the item one lot holds, in the item's unit, such as 10 for a 10 m roll of a material counted in
    /// metres, or 1000 for a 1 kg spool of filament, counted in grams.
    #[cfg_attr(feature = "utoipa", schema(value_type = Positive<Scalar>))]
    #[patch(attribute(cfg_attr(feature = "utoipa", schema(value_type = Option<Positive<Scalar>>))))]
    pub quantity_per_lot: Positive<Scalar>,
}

/// An offer to create for an item, which the route creating it names.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Deserialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct NewOffer {
    pub supplier_id: SupplierId,
    #[cfg_attr(feature = "serde", serde(default))]
    pub brand: Option<NonBlank>,
    /// The address of its page on the supplier's website.
    #[cfg_attr(feature = "serde", serde(default))]
    pub link: Option<WebAddress>,
    /// The price of one lot.
    pub lot_price: NonNegative<Price>,
    /// How much of the item one lot holds, in the item's unit.
    #[cfg_attr(feature = "utoipa", schema(value_type = Positive<Scalar>))]
    pub quantity_per_lot: Positive<Scalar>,
}

/// The price of one unit of an offer's item: its lot price over its quantity per lot. Two unit prices are equal when
/// they hold the same price per unit, such as 12.90 € for 10 m and 25.80 € for 20 m.
#[derive(Debug, Clone, Copy)]
pub struct UnitPrice {
    pub lot_price: NonNegative<Price>,
    pub quantity_per_lot: Positive<Scalar>,
}

/// An offer to create for a filament, which the route creating it names: a lot of one spool of 1 kg.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Deserialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct NewFilamentOffer {
    pub supplier_id: SupplierId,
    /// The address of its page on the supplier's website.
    #[cfg_attr(feature = "serde", serde(default))]
    pub link: Option<WebAddress>,
    /// The price of one spool of 1 kg.
    pub lot_price: NonNegative<Price>,
}

/// The offers of an item, read beside it: the unit price of each, from the oldest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemOffers {
    pub unit_prices: Vec<UnitPrice>,
}

/// Which offers to find: every one, or only those of a material, a filament or a supplier.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct OfferFilter {
    pub material_id: Option<MaterialId>,
    pub filament_id: Option<FilamentId>,
    pub supplier_id: Option<SupplierId>,
}

impl OfferItem {
    /// The quantity every lot of the item holds, when the item imposes one: a filament comes in spools of 1 kg.
    pub fn fixed_quantity_per_lot(self) -> Option<Mass> {
        match self {
            Self::Material(_) => None,
            // 1 kg, in grams, the unit a filament is counted in.
            Self::Filament(_) => Some(NewFilamentOffer::spool()),
        }
    }

    pub fn material_id(self) -> Option<MaterialId> {
        match self {
            Self::Material(id) => Some(id),
            Self::Filament(_) => None,
        }
    }

    pub fn filament_id(self) -> Option<FilamentId> {
        match self {
            Self::Material(_) => None,
            Self::Filament(id) => Some(id),
        }
    }
}

impl FromRow<'_, PgRow> for OfferItem {
    fn from_row(row: &PgRow) -> Result<Self, sqlx::Error> {
        let material_id = row.try_get("material_id")?;
        let filament_id = row.try_get("filament_id")?;

        match (material_id, filament_id) {
            (Some(id), None) => Ok(Self::Material(id)),
            (None, Some(id)) => Ok(Self::Filament(id)),
            _ => Err(sqlx::Error::ColumnDecode {
                index: "material_id".to_owned(),
                source: "an offer belongs to exactly one material or filament".into(),
            }),
        }
    }
}

impl Identity for Offer {
    type Id = OfferId;
}

impl Entity for Offer {
    type Context = ();
    type New = Validated<Self>;
    type Effect = ();

    fn validate(self, _: &Self::Context) -> Result<Validated<Self>, Error> {
        // An item imposing a quantity per lot is counted in grams, the unit a mass is stored in.
        if let Some(fixed) = self.item.fixed_quantity_per_lot()
            && Mass::from_grams(self.quantity_per_lot.value()) != fixed
        {
            return Err(OfferError::InvalidQuantityPerLot.into());
        }

        if matches!(self.item, OfferItem::Filament(_)) && self.brand.is_some() {
            return Err(OfferError::FilamentOfferHasBrand.into());
        }

        Ok(Validated::new(self))
    }
}

impl Offer {
    pub fn unit_price(&self) -> UnitPrice {
        UnitPrice {
            lot_price: self.lot_price,
            quantity_per_lot: self.quantity_per_lot,
        }
    }

    /// The offer with the lowest unit price among `offers`, the first of those that tie, or none without offers.
    pub fn best<'a>(offers: impl IntoIterator<Item = &'a Record<Self>>) -> Option<&'a Record<Self>> {
        offers.into_iter().min_by_key(|offer| offer.unit_price())
    }
}

impl NewOffer {
    /// The offer of `item` this one describes.
    pub fn offer(self, item: OfferItem) -> Offer {
        Offer {
            item,
            supplier_id: self.supplier_id,
            brand: self.brand,
            link: self.link,
            lot_price: self.lot_price,
            quantity_per_lot: self.quantity_per_lot,
        }
    }
}

impl NewFilamentOffer {
    /// The same offer as a lot of one 1 kg spool.
    pub fn into_new_offer(self) -> Result<NewOffer, Error> {
        Ok(NewOffer {
            supplier_id: self.supplier_id,
            brand: None,
            link: self.link,
            lot_price: self.lot_price,
            quantity_per_lot: Positive::new(Scalar::from_number(Self::spool().value()))?,
        })
    }
    fn spool() -> Mass {
        Mass::from_grams(1000)
    }
}

impl ItemOffers {
    /// The lowest unit price among the offers, compared exactly; none without offers.
    pub fn best_price(&self) -> Option<UnitPrice> {
        self.unit_prices.iter().copied().min()
    }
}

impl FromRow<'_, PgRow> for ItemOffers {
    /// Reads the lot prices and quantities per lot of the offers from the `offer_lot_prices` and `offer_quantities`
    /// arrays, in the same order.
    fn from_row(row: &PgRow) -> Result<Self, sqlx::Error> {
        let lot_prices: Vec<Decimal> = row.try_get("offer_lot_prices")?;
        let quantities: Vec<Decimal> = row.try_get("offer_quantities")?;

        let unit_prices = lot_prices
            .into_iter()
            .zip(quantities)
            .map(|(lot_price, quantity_per_lot)| {
                Some(UnitPrice {
                    lot_price: NonNegative::new(Price::from_euros(lot_price)).ok()?,
                    quantity_per_lot: Positive::new(Scalar::from_number(quantity_per_lot)).ok()?,
                })
            })
            .collect::<Option<_>>()
            .ok_or_else(|| sqlx::Error::Decode("an offer's lot price or quantity per lot is out of bounds".into()))?;

        Ok(Self { unit_prices })
    }
}

impl UnitPrice {
    /// The price of one unit of the item, exact, carried to ten decimal places when a decimal cannot hold it. Fails
    /// only when it is too large for a decimal.
    pub fn price(self) -> Result<Price, InexactError> {
        Exact::from(*self.lot_price)
            .checked_divided_by(self.quantity_per_lot.value())?
            .carried()
    }

    /// The price of one kilogram of an item counted in grams, such as a filament, exact, carried to ten decimal
    /// places when a decimal cannot hold it. Fails only when it is too large for a decimal.
    pub fn price_per_mass(self) -> Result<PricePerMass, InexactError> {
        Exact::from(*self.lot_price)
            .checked_per(Exact::from(Mass::from_grams(self.quantity_per_lot.value())))?
            .carried()
    }
}

impl Record<Offer> {
    /// Appends the offer's lot price and quantity per lot to its price history.
    async fn append_to_price_history(&self, transaction: &mut Transaction<'_>) -> Result<(), Error> {
        sqlx::query("INSERT INTO offer_prices (offer_id, lot_price, quantity_per_lot) VALUES ($1, $2, $3)")
            .bind(self.id)
            .bind(self.lot_price)
            .bind(self.quantity_per_lot)
            .execute(transaction.executor())
            .await?;

        Ok(())
    }
}

impl PartialEq for UnitPrice {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl Eq for UnitPrice {}

impl PartialOrd for UnitPrice {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for UnitPrice {
    fn cmp(&self, other: &Self) -> Ordering {
        Exact::from(*self.lot_price)
            .scaled(other.quantity_per_lot.value())
            .cmp(&Exact::from(*other.lot_price).scaled(self.quantity_per_lot.value()))
    }
}

impl ChildOf for Offer {
    type Parent = OfferItem;
    type Input = NewOffer;
    type Base = Self;
    type Filter = OfferFilter;

    fn new_in(parent: Self::Parent, input: &Self::Input) -> Result<<Self as Entity>::New, Error> {
        input.clone().offer(parent).validate(&())
    }
    fn filter(parent: Self::Parent) -> Self::Filter {
        OfferFilter {
            material_id: parent.material_id(),
            filament_id: parent.filament_id(),
            supplier_id: None,
        }
    }

    async fn lock_parent(parent: Self::Parent, tx: &mut Transaction<'_>) -> Result<(), Error> {
        match parent {
            OfferItem::Material(id) => sqlx::query("SELECT id FROM materials WHERE id = $1 FOR UPDATE").bind(id),
            OfferItem::Filament(id) => sqlx::query("SELECT id FROM filaments WHERE id = $1 FOR UPDATE").bind(id),
        }
        .fetch_optional(tx.executor())
        .await?
        .ok_or(Error::NotFound)?;
        Ok(())
    }

    async fn lock_child(parent: Self::Parent, id: Self::Id, transaction: &mut Transaction<'_>) -> Result<(), Error> {
        sqlx::query("SELECT id FROM offers WHERE id = $1 AND (material_id = $2 OR filament_id = $3) FOR UPDATE")
            .bind(id)
            .bind(parent.material_id())
            .bind(parent.filament_id())
            .fetch_optional(transaction.executor())
            .await?
            .ok_or(Error::NotFound)?;
        Ok(())
    }

    async fn parents(
        ids: &[Self::Id],
        tx: &mut Transaction<'_>,
    ) -> Result<std::collections::HashMap<Self::Id, Self::Parent>, Error> {
        Ok(sqlx::query(
            "SELECT id, material_id, filament_id \
             FROM offers \
             WHERE id = ANY($1)",
        )
        .bind(ids)
        .try_map(|row: PgRow| Ok((row.try_get("id")?, OfferItem::from_row(&row)?)))
        .fetch_all(tx.executor())
        .await?
        .into_iter()
        .collect())
    }
}

impl<C: Connection> ReadOnlyRepository<Offer> for C {
    type Filter = OfferFilter;

    async fn find(&mut self, filter: OfferFilter) -> Result<Vec<Record<Offer>>, Error> {
        let records = sqlx::query_as(
            "SELECT * FROM offers \
             WHERE ($1::bigint IS NULL OR material_id = $1) AND ($2::bigint IS NULL OR filament_id = $2) \
             AND ($3::bigint IS NULL OR supplier_id = $3) \
             ORDER BY id",
        )
        .bind(filter.material_id)
        .bind(filter.filament_id)
        .bind(filter.supplier_id)
        .fetch_all(self.executor())
        .await?;

        Ok(records)
    }

    async fn fetch_by_id(&mut self, id: OfferId) -> Result<Record<Offer>, Error> {
        sqlx::query_as("SELECT * FROM offers WHERE id = $1")
            .bind(id)
            .fetch_optional(self.executor())
            .await?
            .ok_or(Error::NotFound)
    }

    async fn fetch_many(&mut self, ids: &[OfferId]) -> Result<Vec<Record<Offer>>, Error> {
        let records = sqlx::query_as("SELECT * FROM offers WHERE id = ANY($1) ORDER BY id")
            .bind(ids)
            .fetch_all(self.executor())
            .await?;

        Ok(records)
    }

    async fn count(&mut self) -> Result<usize, Error> {
        let count = sqlx::query_scalar("SELECT count(*) FROM offers")
            .fetch_one(self.executor())
            .await?;

        usize::from_sql(count)
    }

    async fn fetch_scan(&mut self, offset: usize, size: NonZeroUsize) -> Result<Vec<Record<Offer>>, Error> {
        let records = sqlx::query_as("SELECT * FROM offers ORDER BY id LIMIT $1 OFFSET $2")
            .bind(size.get().to_sql())
            .bind(offset.to_sql())
            .fetch_all(self.executor())
            .await?;

        Ok(records)
    }
}

impl Apply for Offer {
    type Patch = OfferPatch;

    async fn apply(self, patch: Self::Patch, _: &mut Transaction<'_>) -> Result<Self, Error> {
        let mut row = self;
        struct_patch::Patch::apply(&mut row, patch);
        Ok(row)
    }
}

impl<C: Connection> Repository<Offer> for C {
    async fn lock(&mut self, id: OfferId) -> Result<Offer, Error> {
        sqlx::query_as("SELECT * FROM offers WHERE id = $1 FOR UPDATE")
            .bind(id)
            .fetch_optional(self.executor())
            .await?
            .ok_or(Error::NotFound)
    }

    async fn insert(&mut self, row: Validated<Offer>) -> Result<Record<Offer>, Error> {
        let mut transaction = self.begin().await?;
        let row = Repository::<Offer>::validate_row(&mut transaction, row.into_inner(), None).await?;
        let id = sqlx::query_scalar(
            "INSERT INTO offers \
             (material_id, material_unit, filament_id, supplier_id, brand, link, lot_price, quantity_per_lot) \
             SELECT parent.material_id, parent.unit, parent.filament_id, $3, $4, $5, $6, $7 FROM ( \
                 SELECT id AS material_id, unit, NULL::bigint AS filament_id FROM materials WHERE id = $1 \
                 UNION ALL SELECT NULL, NULL, id FROM filaments WHERE id = $2 \
             ) AS parent RETURNING id",
        )
        .bind(row.item.material_id())
        .bind(row.item.filament_id())
        .bind(row.supplier_id)
        .bind(&row.brand)
        .bind(&row.link)
        .bind(row.lot_price)
        .bind(row.quantity_per_lot)
        .fetch_optional(transaction.executor())
        .await?
        .ok_or(Error::ForeignKeyViolation)?;
        let record = Record {
            id,
            data: row.into_inner(),
        };
        record.append_to_price_history(&mut transaction).await?;
        transaction.commit().await?;

        Ok(record)
    }

    async fn update(&mut self, id: OfferId, row: Validated<Offer>) -> Result<(Record<Offer>, ()), Error> {
        let mut transaction = self.begin().await?;
        let row = Repository::<Offer>::validate_row(&mut transaction, row.into_inner(), None).await?;
        let previous = Record {
            id,
            data: Repository::<Offer>::lock(&mut transaction, id).await?,
        };

        if previous.item != row.item {
            return Err(Error::InvalidValue("the item of an offer cannot change".into()));
        }
        sqlx::query(
            "UPDATE offers SET supplier_id = $2, brand = $3, link = $4, lot_price = $5, quantity_per_lot = $6 \
             WHERE id = $1",
        )
        .bind(id)
        .bind(row.supplier_id)
        .bind(&row.brand)
        .bind(&row.link)
        .bind(row.lot_price)
        .bind(row.quantity_per_lot)
        .execute(transaction.executor())
        .await?;
        let record = Record {
            id,
            data: row.into_inner(),
        };
        if (record.lot_price, record.quantity_per_lot) != (previous.lot_price, previous.quantity_per_lot) {
            record.append_to_price_history(&mut transaction).await?;
        }
        transaction.commit().await?;

        Ok((record, ()))
    }

    /// Deletes the offer and its price history for good. Fails with [`Error::NotFound`] when it does not exist.
    async fn delete(&mut self, id: OfferId) -> Result<(), Error> {
        let result = sqlx::query("DELETE FROM offers WHERE id = $1")
            .bind(id)
            .execute(self.executor())
            .await?;

        if result.rows_affected() == 0 {
            return Err(Error::NotFound);
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use acebau_unit::Decimal;
    use rust_decimal::dec;
    use sqlx::PgPool;

    use super::*;
    use crate::{
        Database, IsolationLevel,
        models::{MaterialUnit, Supplier},
        testing::{assert_repository_contract, name, offer, store_offer_dependencies, store_offers, validated},
        views::{OfferPrice, OfferPriceFilter},
    };

    /// The lot prices and quantities per lot in the price history of the offer `id`, oldest first.
    async fn history(database: &mut Database, id: OfferId) -> Vec<(Decimal, Decimal)> {
        let filter = OfferPriceFilter {
            offer_id: Some(id),
            ..OfferPriceFilter::default()
        };

        database
            .view::<OfferPrice>()
            .find(filter)
            .await
            .unwrap()
            .into_iter()
            .map(|price| (price.lot_price.value(), price.quantity_per_lot.value()))
            .collect()
    }

    #[test]
    fn the_best_offer_has_the_lowest_unit_price_compared_exactly() {
        let records: Vec<_> = [offer(dec!(12.90), dec!(10)), offer(dec!(25), dec!(20))]
            .into_iter()
            .zip(1..)
            .map(|(data, id)| Record { id: OfferId(id), data })
            .collect();

        assert_eq!(Offer::best(&records), Some(&records[1]));
        assert_eq!(Offer::best(&[]), None);
        assert_eq!(
            offer(dec!(12.90), dec!(10)).unit_price(),
            offer(dec!(25.80), dec!(20)).unit_price()
        );
        assert!(offer(dec!(1), dec!(3)).unit_price() < offer(dec!(0.34), dec!(1)).unit_price());
    }

    #[test]
    fn a_filament_offer_is_a_lot_of_one_kilogram() {
        let material = offer(dec!(19.99), dec!(500));
        let spool = Offer {
            item: OfferItem::Filament(FilamentId(1)),
            ..offer(dec!(19.99), dec!(1000))
        };
        let short_spool = Offer {
            quantity_per_lot: Positive::new(Scalar::from_number(dec!(500))).unwrap(),
            ..spool.clone()
        };

        assert!(material.validate(&()).is_ok());
        assert!(spool.validate(&()).is_ok());
        assert!(matches!(short_spool.validate(&()), Err(Error::InvalidValue(_))));
    }

    #[test]
    fn a_child_offer_uses_the_offers_validation() {
        let offer = Offer {
            item: OfferItem::Filament(FilamentId(1)),
            brand: Some(NonBlank::new("Acme").unwrap()),
            ..offer(dec!(19.99), dec!(1000))
        };

        assert!(matches!(
            crate::Child::new(offer.item, offer).validate(&()),
            Err(Error::InvalidValue(_))
        ));
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn child_reads_see_the_same_snapshot_without_locking_parent_or_offer(pool: PgPool) {
        let mut database = Database::from(pool.clone());
        let id = store_offers(&mut database, &[offer(dec!(12.90), dec!(10))])
            .await
            .into_iter()
            .next()
            .unwrap();
        let parent = OfferItem::Material(MaterialId(1));
        let wrong = OfferItem::Material(MaterialId(2));
        let mut other = Database::from(pool);
        let mut writer = other.begin().await.unwrap();
        Offer::lock_parent(parent, &mut writer).await.unwrap();
        writer.repository::<Offer>().delete(id).await.unwrap();

        let mut reader = database.begin_with(IsolationLevel::RepeatableRead).await.unwrap();
        sqlx::query("SET LOCAL lock_timeout = '100ms'")
            .execute(reader.executor())
            .await
            .unwrap();

        let rows = reader
            .repository::<crate::Child<Offer>>()
            .find(Some(parent))
            .await
            .unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].id, (parent, id));
        assert_eq!(
            reader
                .repository::<crate::Child<Offer>>()
                .fetch_many(&[(wrong, id), (parent, id)])
                .await
                .unwrap(),
            rows
        );
        assert!(
            reader
                .repository::<crate::Child<Offer>>()
                .deletion_impact((parent, id))
                .await
                .unwrap()
                .is_empty()
        );
        writer.commit().await.unwrap();

        assert_eq!(
            reader
                .repository::<crate::Child<Offer>>()
                .fetch_by_id((parent, id))
                .await
                .unwrap(),
            rows[0]
        );
        assert!(matches!(
            reader
                .repository::<crate::Child<Offer>>()
                .fetch_by_id((wrong, id))
                .await,
            Err(Error::NotFound)
        ));
        reader.commit().await.unwrap();
        assert!(matches!(
            database.repository::<Offer>().fetch_by_id(id).await,
            Err(Error::NotFound)
        ));
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn a_wrong_parent_offer_update_does_not_lock_the_actual_parent(pool: PgPool) {
        let mut database = Database::from(pool.clone());
        let id = store_offers(&mut database, &[offer(dec!(12.90), dec!(10))])
            .await
            .into_iter()
            .next()
            .unwrap();
        sqlx::query("INSERT INTO materials (name, unit) VALUES ('Cordon', 'metre')")
            .execute(&pool)
            .await
            .unwrap();
        let mut actual_parent = database.begin().await.unwrap();
        sqlx::query("SELECT id FROM materials WHERE id = 1 FOR UPDATE")
            .execute(actual_parent.executor())
            .await
            .unwrap();
        let mut other = Database::from(pool);
        let mut request = other.begin().await.unwrap();
        sqlx::query("SET LOCAL lock_timeout = '100ms'")
            .execute(request.executor())
            .await
            .unwrap();

        let result = request
            .repository::<crate::Child<Offer>>()
            .patch((OfferItem::Material(MaterialId(2)), id), OfferPatch::default())
            .await;

        assert!(matches!(result, Err(Error::NotFound)));
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn a_change_of_lot_price_or_quantity_adds_to_the_price_history(pool: PgPool) {
        let mut database = Database::from(pool);
        let ids = store_offers(
            &mut database,
            &[offer(dec!(12.90), dec!(10)), offer(dec!(25), dec!(20))],
        )
        .await;

        let lot_price = OfferPatch {
            lot_price: Some(NonNegative::new(Price::from_euros(dec!(11.90))).unwrap()),
            ..OfferPatch::default()
        };

        let brand = OfferPatch {
            brand: Some(Some(NonBlank::new("Lumi").unwrap())),
            ..OfferPatch::default()
        };

        database.repository::<Offer>().patch(ids[0], lot_price).await.unwrap();
        database.repository::<Offer>().patch(ids[1], brand).await.unwrap();

        let quantity = OfferPatch {
            quantity_per_lot: Some(Positive::new(Scalar::from_number(dec!(12))).unwrap()),
            ..OfferPatch::default()
        };

        database.repository::<Offer>().patch(ids[0], quantity).await.unwrap();

        assert_eq!(
            history(&mut database, ids[0]).await,
            [
                (dec!(12.90), dec!(10)),
                (dec!(11.90), dec!(10)),
                (dec!(11.90), dec!(12))
            ]
        );
        assert_eq!(history(&mut database, ids[1]).await, [(dec!(25), dec!(20))]);
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn changing_the_unit_of_a_material_with_offers_fails_without_changing_the_offer(pool: PgPool) {
        let mut database = Database::from(pool);
        let ids = store_offers(&mut database, &[offer(dec!(12.90), dec!(10))]).await;
        let patch = crate::models::MaterialPatch {
            unit: Some(MaterialUnit::Piece),
            ..crate::models::MaterialPatch::default()
        };

        assert!(matches!(
            database
                .repository::<crate::models::Material>()
                .patch(MaterialId(1), patch)
                .await,
            Err(Error::UnitInUse)
        ));
        assert_eq!(
            database.repository::<Offer>().fetch_by_id(ids[0]).await.unwrap().data,
            offer(dec!(12.90), dec!(10))
        );
        assert_eq!(history(&mut database, ids[0]).await, [(dec!(12.90), dec!(10))]);
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn an_offer_belongs_to_a_filament_and_goes_with_it(pool: PgPool) {
        let mut database = Database::from(pool);

        let materials = store_offers(&mut database, &[offer(dec!(12.90), dec!(10))]).await;
        sqlx::query(
            "INSERT INTO filaments (brand, kind_id, colour, shade) \
             SELECT 'Elegoo', id, 'Café', '#6f4e37' FROM referential_entries \
             WHERE builtin = 'filament_kind' AND name = 'PLA Matte'",
        )
        .execute(database.executor())
        .await
        .unwrap();

        let invalid_shade =
            sqlx::query("INSERT INTO filaments (brand, colour, shade) VALUES ('Elegoo', 'Blanc', '#FFFFFF')")
                .execute(database.executor())
                .await;

        assert!(invalid_shade.is_err(), "a shade is lowercase #rrggbb");

        let spool = Offer {
            item: OfferItem::Filament(FilamentId(1)),
            ..offer(dec!(19.99), dec!(1000))
        };

        let short_spool = sqlx::query(
            "INSERT INTO offers (filament_id, supplier_id, lot_price, quantity_per_lot) \
             VALUES (1, 1, 10, 500)",
        )
        .execute(database.executor())
        .await;

        assert!(short_spool.is_err(), "a filament offer is a lot of 1000 g");

        let id = database
            .repository::<Offer>()
            .insert(&spool.clone().validate(&()).unwrap())
            .await
            .unwrap()
            .id;

        let mut filament_offers = database.repository::<Offer>().child(spool.item);

        assert!(matches!(
            filament_offers.deletion_impact(materials[0]).await,
            Err(Error::NotFound)
        ));
        assert!(matches!(
            filament_offers.replace(id, materials[0]).await,
            Err(Error::Replacement(crate::ReplacementError::Unknown))
        ));
        assert_eq!(filament_offers.fetch_by_id(id).await.unwrap().data, spool);

        let short_lot = OfferPatch {
            quantity_per_lot: Some(Positive::new(Scalar::from_number(dec!(500))).unwrap()),
            ..OfferPatch::default()
        };

        assert!(matches!(
            database.repository::<Offer>().patch(id, short_lot).await,
            Err(Error::InvalidValue(_))
        ));
        assert!(
            sqlx::query("UPDATE offers SET quantity_per_lot = 500 WHERE id = $1")
                .bind(id)
                .execute(database.executor())
                .await
                .is_err(),
            "a stored filament offer stays a lot of 1000 g"
        );

        let filter = OfferFilter {
            filament_id: Some(FilamentId(1)),
            ..OfferFilter::default()
        };
        let offers = database.repository::<Offer>().find(filter).await.unwrap();

        assert_eq!(offers, [Record { id, data: spool }]);

        let both = sqlx::query(
            "INSERT INTO offers (material_id, material_unit, filament_id, supplier_id, lot_price, quantity_per_lot) \
             VALUES (1, 'metre', 1, 1, 1, 1)",
        )
        .execute(database.executor())
        .await;

        assert!(both.is_err(), "an offer belongs to one item only");

        database
            .repository::<crate::models::Filament>()
            .delete(FilamentId(1))
            .await
            .unwrap();

        assert_eq!(
            database.repository::<Offer>().count().await.unwrap(),
            1,
            "deleting a filament deletes its offers only"
        );
        assert!(history(&mut database, id).await.is_empty());
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn a_replacement_keeps_its_offer_until_commit(pool: PgPool) {
        let mut database = Database::from(pool);
        let offers = store_offers(&mut database, &[offer(dec!(1), dec!(1)), offer(dec!(2), dec!(1))]).await;
        let item = OfferItem::Material(MaterialId(1));
        let mut other = database.clone();
        let mut transaction = database.begin().await.unwrap();

        transaction
            .repository::<Offer>()
            .child(item)
            .replace(offers[0], offers[1])
            .await
            .unwrap();

        let lock = sqlx::query("SELECT id FROM offers WHERE id = $1 FOR UPDATE NOWAIT")
            .bind(offers[1])
            .execute(other.executor())
            .await;

        assert_eq!(
            lock.unwrap_err().as_database_error().unwrap().code().as_deref(),
            Some("55P03")
        );
        transaction.commit().await.unwrap();

        let mut children = database.repository::<Offer>().child(item);

        assert!(matches!(
            children.replace(offers[1], offers[0]).await,
            Err(Error::Replacement(crate::ReplacementError::Unknown))
        ));
        assert_eq!(children.find().await.unwrap()[0].id, offers[1]);
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn deleting_a_supplier_deletes_its_offers_and_their_history(pool: PgPool) {
        let mut database = Database::from(pool);
        let ids = store_offers(&mut database, &[offer(dec!(12.90), dec!(10))]).await;

        database.repository::<Supplier>().delete(SupplierId(1)).await.unwrap();

        assert!(database.repository::<Offer>().fetch_all().await.unwrap().is_empty());
        assert!(history(&mut database, ids[0]).await.is_empty());
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn follows_the_repository_contract(pool: PgPool) {
        let mut database = Database::from(pool);

        store_offer_dependencies(&mut database).await;
        assert_repository_contract::<Offer, _, _>(
            &mut database,
            [dec!(20), dec!(15), dec!(10)].map(|price| validated(offer(price, dec!(10)))),
            Clone::clone,
            || OfferPatch {
                brand: Some(Some(name("Acme"))),
                ..Default::default()
            },
            |row| row.brand = Some(name("Acme")),
            |row| &row.id,
        )
        .await;
    }
}
