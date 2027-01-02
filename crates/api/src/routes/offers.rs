//! The offers to buy materials and filaments, each from a supplier, as every route answers them.

use acebau_database::{
    Connection, Entity, Error, Record, Transaction,
    models::{FilamentId, Material, MaterialId, NewMaterial, Offer, OfferFilter, OfferId, OfferItem},
};
use acebau_unit::Price;
use serde::Serialize;

/// An offer with the price of one unit of its item, calculated each time it is read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, utoipa::ToSchema)]
pub struct OfferResponse {
    pub id: OfferId,
    /// The material offered, or null for a filament.
    #[schema(required = true)]
    pub material_id: Option<MaterialId>,
    /// The filament offered, or null for a material.
    #[schema(required = true)]
    pub filament_id: Option<FilamentId>,
    #[serde(flatten)]
    pub offer: Offer,
    /// The price of one unit of its item, its lot price over its quantity per lot, excluding VAT; null when too large
    /// to be calculated.
    #[schema(required = true)]
    pub unit_price: Option<Price>,
}

pub(super) struct OfferCopy {
    source: OfferItem,
    destination: OfferItem,
}

impl From<Record<Offer>> for OfferResponse {
    fn from(offer: Record<Offer>) -> Self {
        Self {
            id: offer.id,
            material_id: offer.item.material_id(),
            filament_id: offer.item.filament_id(),
            unit_price: offer.unit_price().price().ok(),
            offer: offer.data,
        }
    }
}

impl OfferCopy {
    /// Creates a material with copies of the source's current offers and fresh price histories.
    /// Fails when the source is missing, the units differ, or the material or its offers cannot be stored.
    pub(super) async fn create_material(
        source: MaterialId,
        material: &NewMaterial,
        transaction: &mut Transaction<'_>,
    ) -> Result<Record<Material>, Error> {
        let source_material = transaction.repository::<Material>().fetch_by_id(source).await?;

        source_material.validate_offer_copy_unit(material.unit)?;

        let created = transaction.repository::<Material>().insert(material).await?;

        Self {
            source: OfferItem::Material(source),
            destination: OfferItem::Material(created.id),
        }
        .insert(transaction)
        .await?;

        Ok(created)
    }

    /// Copies current offers between existing filaments, starting fresh price histories.
    /// Fails as offer validation and insertion do.
    pub(super) async fn insert_filament_offers(
        source: FilamentId,
        destination: FilamentId,
        transaction: &mut Transaction<'_>,
    ) -> Result<(), Error> {
        Self {
            source: OfferItem::Filament(source),
            destination: OfferItem::Filament(destination),
        }
        .insert(transaction)
        .await
    }

    async fn insert(self, transaction: &mut Transaction<'_>) -> Result<(), Error> {
        let filter = OfferFilter {
            material_id: self.source.material_id(),
            filament_id: self.source.filament_id(),
            ..OfferFilter::default()
        };

        let offers = transaction.repository::<Offer>().find(filter).await?;

        for offer in offers {
            let copy = Offer {
                item: self.destination,
                ..offer.data
            }
            .validate(&())?;

            transaction.repository::<Offer>().insert(&copy).await?;
        }

        Ok(())
    }
}
