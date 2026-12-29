//! The values read, aggregated or computed from the database rather than stored as records of their own: the brands
//! and colour names filaments use, the print profiles of machine models, the price history of offers, the offers of
//! suppliers with their items, what product variants cost to make, what they sell for and the margins they leave, and
//! what their SKUs are made from.

pub mod accounting;
pub mod bank;
mod bank_candidate;
mod book;
mod filament_brand;
mod filament_colour;
mod file_listing;
mod machine_model_print_profile;
mod offer_price;
mod product_candidate;
mod product_variant_cost;
mod product_variant_figures;
mod product_version_figures;
mod sku_spec;
mod supplier_offer;

use crate::Error;
pub use crate::views::{
    bank_candidate::{BankCandidate, BankMatches},
    book::BookEntry,
    filament_brand::FilamentBrand,
    filament_colour::FilamentColour,
    file_listing::{FileListing, FileUse, FileUseFilter},
    machine_model_print_profile::{MachineModelPrintProfile, MachineModelPrintProfileFilter},
    offer_price::{OfferPrice, OfferPriceFilter},
    product_candidate::ProductCandidate,
    product_variant_cost::{
        CostSplit, ManufacturingCost, MissingCost, ProductVariantCost, ProductVariantCostFilter, RecipeCostPreview,
        RecipeLineCost,
    },
    product_variant_figures::{
        BindingTarget, Margin, ProductVariantFigures, ProductVariantFiguresFilter, SuggestedPrice,
    },
    product_version_figures::{ProductVersionFigures, ProductVersionFiguresFilter, Span},
    sku_spec::{OtherVariants, SkuSpec, SkuSpecFilter},
    supplier_offer::{SupplierOffer, SupplierOfferFilter},
};

/// All rows matching a filter and their summary from the same snapshot.
#[derive(Debug, PartialEq, Eq)]
pub struct Selection<T, S> {
    pub rows: Vec<T>,
    pub summary: S,
}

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

/// A view that can summarize a complete selection.
pub trait SummarizedView<T>: View<T> {
    /// The aggregate over all matching rows.
    type Summary: Send;

    /// The summary of the rows kept by `filter`, including when none match.
    fn summarize(&mut self, filter: &Self::Filter) -> impl Future<Output = Result<Self::Summary, Error>> + Send;
}
