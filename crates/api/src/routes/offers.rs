//! The offers to buy materials and filaments, each from a supplier, as every route answers them.

use acebau_database::{
    Connection, Entity, Error, Record, Transaction,
    models::{FilamentId, MaterialId, Offer, OfferFilter, OfferId, OfferItem},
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

pub(super) enum OfferCopy {
    Material {
        source: MaterialId,
        destination: MaterialId,
    },
    Filament {
        source: FilamentId,
        destination: FilamentId,
    },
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
    /// Copies the source's current offers, starting new price histories. Both items must exist, and material copies
    /// must use the source's unit. Fails as offer validation and insertion do.
    pub(super) async fn insert(self, transaction: &mut Transaction<'_>) -> Result<(), Error> {
        let (source, destination) = match self {
            Self::Material { source, destination } => (OfferItem::Material(source), OfferItem::Material(destination)),
            Self::Filament { source, destination } => (OfferItem::Filament(source), OfferItem::Filament(destination)),
        };

        let filter = OfferFilter {
            material_id: source.material_id(),
            filament_id: source.filament_id(),
            ..OfferFilter::default()
        };

        let offers = transaction.repository::<Offer>().find(filter).await?;

        for offer in offers {
            let copy = Offer {
                item: destination,
                ..offer.data
            }
            .validate(&())?;

            transaction.repository::<Offer>().insert(&copy).await?;
        }

        Ok(())
    }
}
