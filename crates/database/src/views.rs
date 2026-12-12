//! The values read, aggregated or computed from the database rather than stored as records of their own: the brands
//! and colour names filaments use, and the price history of offers.

mod filament_brand;
mod filament_colour;
mod offer_price;

use crate::Error;
pub use crate::views::{
    filament_brand::FilamentBrand,
    filament_colour::FilamentColour,
    offer_price::{OfferPrice, OfferPriceFilter},
};

/// The values of type `T` that have no identity of their own, read only.
pub trait View<T> {
    /// What narrows down the values to find; its default keeps every value.
    type Filter: Default + Send;

    /// The values `filter` keeps, in the type's natural order.
    fn find(&mut self, filter: Self::Filter) -> impl Future<Output = Result<Vec<T>, Error>> + Send;

    /// Every value, in the type's natural order.
    fn fetch_all(&mut self) -> impl Future<Output = Result<Vec<T>, Error>> + Send {
        self.find(Self::Filter::default())
    }
}
