//! Offers, their price history and their PostgreSQL storage.

use std::cmp::Ordering;

use acebau_unit::{Decimal, Exact, InexactError, Mass, Price, PricePerMass, Scalar, WideScalar};
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, Row, postgres::PgRow};
use struct_patch::Patch;
use thiserror::Error;

use crate::{
    ChildOf, Connection, Entity, Error, Executor, Handle, Identity, ReadOnlyRepository, Record, Replace, Repository,
    Transaction, Validated,
    handle::AsRepository,
    models::{Filament, FilamentId, Material, MaterialId, SupplierId},
    repository::Update,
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
    /// Only filament offers specify a number of spools per pack.
    #[error("a pack size in spools is required for filament offers and forbidden for materials")]
    InvalidSpoolPack,
    /// A material copy must count its supplier lots in the source material’s unit.
    #[error("the material and its offer source use different units")]
    DifferentMaterialUnit,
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
    /// Whole 1 kg spools ordered together. Null for materials.
    #[cfg_attr(feature = "utoipa", schema(value_type = Option<Positive<i32>>, required = true))]
    #[patch(attribute(cfg_attr(feature = "utoipa", schema(value_type = Option<Positive<i32>>))))]
    pub spools_per_pack: Option<Positive<i32>>,
    /// The item offered; it never changes.
    #[patch(skip)]
    #[sqlx(flatten)]
    #[cfg_attr(feature = "serde", serde(skip))]
    pub item: OfferItem,
    pub supplier_id: SupplierId,
    pub brand: Option<NonBlank>,
    /// The address of its page on the supplier's website.
    pub link: Option<WebAddress>,
    /// The price of one material lot or one 1 kg spool of filament.
    pub lot_price: NonNegative<Price>,
    /// The quantity covered by the price, in the item's unit. Always 1000 for a filament, counted in grams.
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

/// An offer for a filament priced per kilogram and sold in packs of 1 kg spools.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Deserialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct NewFilamentOffer {
    pub supplier_id: SupplierId,
    /// The address of its page on the supplier's website.
    #[cfg_attr(feature = "serde", serde(default))]
    pub link: Option<WebAddress>,
    /// Whole spools ordered together. Defaults to one.
    #[cfg_attr(feature = "utoipa", schema(value_type = Option<Positive<i32>>))]
    pub spools_per_pack: Option<Positive<i32>>,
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

    const TABLE: &'static str = "offers";
    const ORDER_BY: &'static str = "id";
}

impl Entity for Offer {
    type Context = ();
    type New = Validated<Self>;
    type Patch = OfferPatch;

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

        if self.item.filament_id().is_some() != self.spools_per_pack.is_some() {
            return Err(OfferError::InvalidSpoolPack.into());
        }

        Ok(Validated::new(self))
    }
}

impl ChildOf<Material> for Offer {
    const PARENT_KEY: &'static str = "material_id";

    fn parent_id(&self) -> Option<MaterialId> {
        self.item.material_id()
    }
}

impl ChildOf<Filament> for Offer {
    const PARENT_KEY: &'static str = "filament_id";

    fn parent_id(&self) -> Option<FilamentId> {
        self.item.filament_id()
    }
}

impl Offer {
    /// The smallest quantity that can be ordered, in the item's stock unit.
    pub fn order_size(&self) -> WideScalar {
        let quantity = WideScalar::from(*self.quantity_per_lot);

        match self.spools_per_pack {
            Some(size) => &quantity * &WideScalar::from(Scalar::from_number(*size)),
            None => quantity,
        }
    }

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
            spools_per_pack: None,
            supplier_id: self.supplier_id,
            brand: self.brand,
            link: self.link,
            lot_price: self.lot_price,
            quantity_per_lot: self.quantity_per_lot,
        }
    }
}

impl NewFilamentOffer {
    /// The price of a single spool and the pack size to order.
    pub fn offer(self, filament_id: FilamentId) -> Result<Offer, Error> {
        Ok(Offer {
            item: OfferItem::Filament(filament_id),
            spools_per_pack: Some(self.spools_per_pack.unwrap_or(Positive::new(1)?)),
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

impl Handle<'_, Transaction<'_>, Offer, AsRepository> {
    /// Records the first lot price and quantity per lot, then each change to either.
    async fn record_price(mut self, offer: &Record<Offer>) -> Result<(), Error> {
        sqlx::query("INSERT INTO offer_prices (offer_id, lot_price, quantity_per_lot) SELECT $1, $2, $3 \
             WHERE NOT EXISTS (SELECT FROM \
                 (SELECT lot_price, quantity_per_lot FROM offer_prices WHERE offer_id=$1 ORDER BY id DESC LIMIT 1) latest \
             WHERE lot_price=$2 AND quantity_per_lot=$3)")
            .bind(offer.id)
            .bind(offer.lot_price)
            .bind(offer.quantity_per_lot)
            .execute(self.executor())
            .await?;

        Ok(())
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
}

impl<C: Connection> Repository<Offer> for C {
    /// Stores a new offer, starting its price history. Fails with [`Error::ForeignKeyViolation`] when its supplier or its item
    /// does not exist.
    async fn insert(&mut self, entity: &Validated<Offer>) -> Result<Record<Offer>, Error> {
        let offer: &Offer = entity;
        let mut transaction = self.begin().await?;

        let id = sqlx::query_scalar(
            "INSERT INTO offers \
             (material_id, material_unit, filament_id, supplier_id, brand, link, lot_price, quantity_per_lot, spools_per_pack) \
             SELECT parent.material_id, parent.unit, parent.filament_id, $3, $4, $5, $6, $7, $8 FROM ( \
                 SELECT id AS material_id, unit, NULL::bigint AS filament_id FROM materials WHERE id = $1 \
                 UNION ALL SELECT NULL, NULL, id FROM filaments WHERE id = $2 \
             ) AS parent RETURNING id",
        )
        .bind(offer.item.material_id())
        .bind(offer.item.filament_id())
        .bind(offer.supplier_id)
        .bind(&offer.brand)
        .bind(&offer.link)
        .bind(offer.lot_price)
        .bind(offer.quantity_per_lot)
        .bind(offer.spools_per_pack)
        .fetch_optional(transaction.executor())
        .await?
        .ok_or(Error::ForeignKeyViolation)?;

        let record = Record {
            id,
            data: offer.clone(),
        };

        transaction.repository::<Offer>().record_price(&record).await?;
        transaction.commit().await?;

        Ok(record)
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

impl<C: Connection> Update<Offer> for C {
    async fn update(&mut self, id: OfferId, row: Validated<Offer>) -> Result<Record<Offer>, Error> {
        let mut transaction = self.begin().await?;

        let record: Record<Offer> = sqlx::query_as(
            "UPDATE offers SET supplier_id = $2, brand = $3, link = $4, lot_price = $5, quantity_per_lot = $6, spools_per_pack = $9 \
             WHERE id = $1 AND material_id IS NOT DISTINCT FROM $7 AND filament_id IS NOT DISTINCT FROM $8 \
             RETURNING *",
        )
        .bind(id)
        .bind(row.supplier_id)
        .bind(&row.brand)
        .bind(&row.link)
        .bind(row.lot_price)
        .bind(row.quantity_per_lot)
        .bind(row.item.material_id())
        .bind(row.item.filament_id())
        .bind(row.spools_per_pack)
        .fetch_optional(transaction.executor())
        .await?
        .ok_or(Error::NotFound)?;

        transaction.repository::<Offer>().record_price(&record).await?;
        transaction.commit().await?;

        Ok(record)
    }
}

impl<C: Connection> Replace<Offer> for C {
    /// Deletes the offer, which nothing refers to, and its price history for good once its replacement is locked until
    /// the transaction ends. Fails with [`Error::NotFound`] when it does not exist, and with
    /// [`ReplacementError::Unknown`](crate::ReplacementError::Unknown) when the replacement is the offer itself or does
    /// not exist.
    async fn replace(&mut self, id: OfferId, replacement_id: OfferId) -> Result<(), Error> {
        let mut transaction = self.begin().await?;

        let ids: Vec<OfferId> = sqlx::query_scalar("SELECT id FROM offers WHERE id IN ($1, $2) ORDER BY id FOR UPDATE")
            .bind(id)
            .bind(replacement_id)
            .fetch_all(transaction.executor())
            .await?;

        if !ids.contains(&id) {
            return Err(Error::NotFound);
        }

        if id == replacement_id || !ids.contains(&replacement_id) {
            return Err(crate::ReplacementError::Unknown.into());
        }

        transaction.repository::<Offer>().delete(id).await?;
        transaction.commit().await
    }
}

#[cfg(test)]
mod tests {
    use acebau_unit::Decimal;
    use rust_decimal::dec;
    use sqlx::PgPool;

    use super::*;
    use crate::{
        Database,
        models::{MaterialUnit, Supplier},
        testing::{
            assert_repository_contract, name, offer, store_filaments, store_offer_dependencies, store_offers, validated,
        },
        views::{OfferPrice, OfferPriceFilter},
    };

    /// The lot prices and quantities per lot in the price history of the offer `id`, oldest first.
    async fn history(database: &mut impl Connection, id: OfferId) -> Vec<(Decimal, Decimal)> {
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
            spools_per_pack: Some(Positive::new(1).unwrap()),
            ..offer(dec!(19.99), dec!(1000))
        };

        let short_spool = Offer {
            quantity_per_lot: Positive::new(Scalar::from_number(dec!(500))).unwrap(),
            ..spool.clone()
        };

        assert!(material.validate(&Default::default()).is_ok());
        assert!(spool.validate(&Default::default()).is_ok());
        assert!(matches!(
            short_spool.validate(&Default::default()),
            Err(Error::InvalidValue(_))
        ));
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
    async fn repeating_a_price_or_changing_only_the_pack_keeps_the_same_history(pool: PgPool) {
        let mut database = Database::from(pool);

        store_filaments(&mut database).await;

        let spool = Offer {
            item: OfferItem::Filament(FilamentId(1)),
            spools_per_pack: Some(Positive::new(1).unwrap()),
            ..offer(dec!(19.99), dec!(1000))
        };

        let id = store_offers(&mut database, &[spool]).await[0];
        let price = NonNegative::new(Price::from_euros(dec!(15))).unwrap();

        for _ in 0..2 {
            let patch = OfferPatch {
                lot_price: Some(price),
                ..OfferPatch::default()
            };

            database.repository::<Offer>().patch(id, patch).await.unwrap();
        }

        let size = Positive::new(5).unwrap();
        let pack = OfferPatch {
            spools_per_pack: Some(Some(size)),
            ..OfferPatch::default()
        };

        database.repository::<Offer>().patch(id, pack).await.unwrap();

        let saved = database.repository::<Offer>().fetch_by_id(id).await.unwrap();

        assert_eq!(saved.spools_per_pack, Some(size));
        assert_eq!(saved.lot_price, price);
        assert_eq!(
            history(&mut database, id).await,
            [(dec!(19.99), dec!(1000)), (dec!(15), dec!(1000))]
        );
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn rolling_back_the_callers_transaction_undoes_offers_and_their_price_history(pool: PgPool) {
        let mut database = Database::from(pool);
        let initial = offer(dec!(12.90), dec!(10)).validate(&()).unwrap();
        let new = offer(dec!(25), dec!(20)).validate(&()).unwrap();

        store_offer_dependencies(&mut database).await;

        let original = database.repository::<Offer>().insert(&initial).await.unwrap();
        let id = original.id;
        let mut transaction = database.begin().await.unwrap();
        let created = transaction.repository::<Offer>().insert(&new).await.unwrap();

        let patch = OfferPatch {
            lot_price: Some(NonNegative::new(Price::from_euros(dec!(11.90))).unwrap()),
            ..OfferPatch::default()
        };

        transaction.repository::<Offer>().patch(id, patch).await.unwrap();
        assert_eq!(
            transaction.repository::<Offer>().fetch_by_id(id).await.unwrap().data,
            offer(dec!(11.90), dec!(10))
        );
        assert_eq!(
            history(&mut transaction, id).await,
            [(dec!(12.90), dec!(10)), (dec!(11.90), dec!(10))]
        );
        assert_eq!(
            transaction.repository::<Offer>().fetch_by_id(created.id).await.unwrap(),
            created
        );
        assert_eq!(history(&mut transaction, created.id).await, [(dec!(25), dec!(20))]);

        transaction.rollback().await.unwrap();

        assert_eq!(database.repository::<Offer>().fetch_all().await.unwrap(), [original]);
        assert_eq!(history(&mut database, id).await, [(dec!(12.90), dec!(10))]);
        assert!(history(&mut database, created.id).await.is_empty());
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
             SELECT 'Extrudo', id, 'Café', '#6f4e37' FROM referential_entries \
             WHERE builtin = 'filament_kind' AND name = 'PLA Matte'",
        )
        .execute(database.executor())
        .await
        .unwrap();

        let invalid_shade =
            sqlx::query("INSERT INTO filaments (brand, colour, shade) VALUES ('Extrudo', 'Blanc', '#FFFFFF')")
                .execute(database.executor())
                .await;

        assert!(invalid_shade.is_err(), "a shade is lowercase #rrggbb");

        let spool = Offer {
            item: OfferItem::Filament(FilamentId(1)),
            spools_per_pack: Some(Positive::new(1).unwrap()),
            ..offer(dec!(19.99), dec!(1000))
        };

        let short_spool = sqlx::query(
            "INSERT INTO offers (filament_id, supplier_id, lot_price, quantity_per_lot, spools_per_pack) \
             VALUES (1, 1, 10, 500, 1)",
        )
        .execute(database.executor())
        .await;

        assert!(short_spool.is_err(), "a filament offer is a lot of 1000 g");

        let id = database
            .repository::<Offer>()
            .insert(&spool.clone().validate(&Default::default()).unwrap())
            .await
            .unwrap()
            .id;

        assert!(matches!(
            database
                .repository::<Offer>()
                .child::<Filament>(FilamentId(1))
                .replace(id, materials[0])
                .await,
            Err(Error::Replacement(crate::ReplacementError::Unknown))
        ));
        assert_eq!(
            database.repository::<Offer>().fetch_by_id(id).await.unwrap().data,
            spool
        );

        let short_lot = OfferPatch {
            quantity_per_lot: Some(Positive::new(Scalar::from_number(dec!(500))).unwrap()),
            ..OfferPatch::default()
        };

        assert!(matches!(
            database.repository::<Offer>().patch(id, short_lot).await,
            Err(Error::InvalidValue(_))
        ));
        assert!(matches!(
            database
                .repository::<Offer>()
                .update(
                    id,
                    Offer {
                        brand: Some(name("Lumi")),
                        ..offer(dec!(1), dec!(1000))
                    }
                    .validate(&())
                    .unwrap()
                )
                .await,
            Err(Error::NotFound)
        ));
        assert_eq!(history(&mut database, id).await, [(dec!(19.99), dec!(1000))]);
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
        let mut other = database.clone();
        let mut transaction = database.begin().await.unwrap();

        transaction
            .repository::<Offer>()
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

        assert!(matches!(
            database.repository::<Offer>().replace(offers[1], offers[0]).await,
            Err(Error::Replacement(crate::ReplacementError::Unknown))
        ));
        assert!(matches!(
            database.repository::<Offer>().replace(offers[1], offers[1]).await,
            Err(Error::Replacement(crate::ReplacementError::Unknown))
        ));
        assert!(matches!(
            database.repository::<Offer>().replace(offers[0], offers[1]).await,
            Err(Error::NotFound)
        ));
        assert_eq!(
            database.repository::<Offer>().fetch_all().await.unwrap()[0].id,
            offers[1]
        );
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
