//! The offers to buy materials and filaments, each from a supplier, as every route answers them.

use acebau_database::{
    Record,
    models::{FilamentId, MaterialId, Offer, OfferId},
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
