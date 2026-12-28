//! What product variants cost to make, from their recipes, the current best offers, and the machines and the labour
//! rate of the environment they are made in.

use std::{
    collections::{HashMap, hash_map::Entry},
    ops::Add,
};

use acebau_unit::{Decimal, Exact, InexactError, Length, Mass, Price, PricePerTime, Scalar};
#[cfg(feature = "serde")]
use serde::Serialize;

use crate::{
    Connection, Error, Expanded, Handle, IsolationLevel, Record, View,
    handle::AsView,
    models::{
        EnvironmentId, Filament, FilamentId, Machine, MachineFilter, MachineModelId, MachineState, Material,
        MaterialId, PrintProfile, PrintProfileFilter, PrintedPieceVersionId, ProductVariant, ProductVariantFilter,
        ProductVariantId, ProductVersion, ProductVersionId, RecipeElement, RecipeLine, RecipeLineFilter, RecipeLineId,
        Settings, ShownCost, UnitPrice,
    },
    types::{NonNegative, Rating},
    views::SuggestedPrice,
};

/// What a recipe line costs, exactly, or why it has no cost.
type ExactLineCost = Result<ManufacturingCost<Exact<Price>>, MissingCost>;

/// What making something costs, excluding VAT, with each printed piece at best price and at best quality.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct ManufacturingCost<P = Price> {
    /// Each printed piece on the profile and machine that print it for least.
    pub best_price: P,
    /// Each printed piece on its best rated profiles, on the one and the machine that print it for least.
    pub best_quality: P,
}

/// Why a line of a variant's recipe has no cost.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize), serde(rename_all = "snake_case"))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema), schema(rename_all = "snake_case"))]
pub enum MissingCost {
    /// Its material has no offer.
    MaterialWithoutOffer,
    /// Its piece's filament has no offer.
    FilamentWithoutOffer,
    /// Its piece's version has no print profile.
    PieceWithoutProfile,
    /// No available machine of its version's environment has a profile for its piece.
    NoMachineCanPrint,
    /// Its cost is too large to be calculated.
    TooLarge,
}

/// What a line of a variant's recipe costs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct RecipeLineCost {
    pub recipe_line_id: RecipeLineId,
    /// What the line's element costs, its count or quantity included; none when it cannot be calculated.
    #[cfg_attr(feature = "utoipa", schema(required = true))]
    pub cost: Option<ManufacturingCost>,
    /// Why the line has no cost; none when it has one.
    #[cfg_attr(feature = "utoipa", schema(required = true))]
    pub missing: Option<MissingCost>,
}

/// What a proposed recipe element would cost, without adding it to a recipe.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize), serde(rename_all = "snake_case"))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema), schema(rename_all = "snake_case"))]
pub enum RecipeCostPreview {
    Cost(ManufacturingCost),
    Missing(MissingCost),
}

/// What a variant costs to make, excluding VAT.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct ProductVariantCost {
    pub product_variant_id: ProductVariantId,
    /// Its recipe lines that have a cost and its labour; none when too large to be calculated.
    #[cfg_attr(feature = "utoipa", schema(required = true))]
    pub manufacturing_cost: Option<ManufacturingCost>,
    /// Whether each line of its recipe has a cost; when not, its manufacturing cost is a minimum.
    pub complete: bool,
    /// Its version's labour time at the labour rate of the version's environment; none when too large to be
    /// calculated.
    #[cfg_attr(feature = "utoipa", schema(required = true))]
    pub labour_cost: Option<Price>,
    /// What each line of its recipe costs, in the recipe's order.
    pub recipe_lines: Vec<RecipeLineCost>,
}

/// Which variants' costs to find: every variant's, or only those of a version, of a variant, or both.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct ProductVariantCostFilter {
    /// Only variants of current versions.
    pub current: bool,
    /// Only the cost of the variant with this identifier.
    pub product_variant: Option<ProductVariantId>,
    /// Only the costs of the variants of the version with this identifier.
    pub product_version: Option<ProductVersionId>,
}

/// A variant's manufacturing cost, the one the settings show, split by what it pays for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct CostSplit<P = Price> {
    /// The whole cost, the sum of the four parts.
    pub total: P,
    /// Its printed pieces, their filament and machine time included.
    pub printing: P,
    /// Its materials other than packaging.
    pub materials: P,
    /// Its materials of the packaging kind.
    pub packaging: P,
    pub labour: P,
}

/// An available machine, as a profile picks it: its environment, its machine model, its nozzle diameter and its exact
/// hourly cost.
#[derive(Debug)]
struct AvailableMachine {
    environment_id: EnvironmentId,
    machine_model_id: MachineModelId,
    nozzle_diameter: Length,
    hourly_cost: Exact<PricePerTime>,
}

/// Where a version's variants are made, and what their labour costs there.
#[derive(Debug)]
struct Production {
    environment_id: EnvironmentId,
    /// The version's labour time at its environment's labour rate.
    labour_cost: Exact<Price>,
}

/// The selected variants and versions with the inputs for their costs and margins.
pub(super) struct CostedVariants {
    pub(super) variants: Vec<Record<ProductVariant>>,
    pub(super) versions: Vec<Record<Expanded<ProductVersion>>>,
    pub(super) basis: CostBasis,
    pub(super) settings: Settings,
}

/// The cost shown for a variant and how many lines it leaves out.
pub(super) struct ShownVariantCost {
    pub(super) split: Option<CostSplit<Exact<Price>>>,
    pub(super) unpriced_lines: usize,
}

/// What the costs of variants' recipe lines and labour are calculated from.
#[derive(Debug)]
pub(super) struct CostBasis {
    /// The recipe lines of each variant that has some, in the recipe's order.
    recipes: HashMap<ProductVariantId, Vec<Record<RecipeLine>>>,
    /// The share a filament's mass is increased by for the filament lost while printing.
    loss_rate: NonNegative<Scalar>,
    machines: Vec<AvailableMachine>,
    /// The print profiles of each printed piece version the recipes use.
    profiles: HashMap<PrintedPieceVersionId, Vec<PrintProfile>>,
    /// The best offer of each filament the recipes use that has offers.
    filament_prices: HashMap<FilamentId, UnitPrice>,
    /// The best offer of each material the recipes use that has offers.
    material_prices: HashMap<MaterialId, UnitPrice>,
    /// Where the variants of each version are made.
    productions: HashMap<ProductVersionId, Production>,
}

impl ProductVariantCostFilter {
    /// The cost of the variant `product_variant_id`.
    pub fn from_product_variant(product_variant_id: ProductVariantId) -> Self {
        Self {
            product_variant: Some(product_variant_id),
            ..Self::default()
        }
    }

    /// The costs of the variants of the version `product_version_id`.
    pub fn from_product_version(product_version_id: ProductVersionId) -> Self {
        Self {
            product_version: Some(product_version_id),
            ..Self::default()
        }
    }
}

impl<P> ManufacturingCost<P> {
    /// `cost` both at best price and at best quality, for what does not depend on a profile.
    fn same(cost: P) -> Self
    where
        P: Clone,
    {
        Self {
            best_price: cost.clone(),
            best_quality: cost,
        }
    }

    /// The one of the two `shown_cost` picks.
    fn shown(self, shown_cost: ShownCost) -> P {
        match shown_cost {
            ShownCost::BestPrice => self.best_price,
            ShownCost::BestQuality => self.best_quality,
        }
    }
}

impl ManufacturingCost<Exact<Price>> {
    /// The cost carried to ten decimal places when a decimal cannot hold it. Fails only when it is too large for a
    /// decimal.
    fn carried(self) -> Result<ManufacturingCost, InexactError> {
        Ok(ManufacturingCost {
            best_price: self.best_price.carried()?,
            best_quality: self.best_quality.carried()?,
        })
    }
}

impl CostSplit<Exact<Price>> {
    /// The split carried to ten decimal places when a decimal cannot hold a part or the total. Fails only when one is
    /// too large for a decimal.
    pub(crate) fn carried(self) -> Result<CostSplit, InexactError> {
        Ok(CostSplit {
            total: self.total.carried()?,
            printing: self.printing.carried()?,
            materials: self.materials.carried()?,
            packaging: self.packaging.carried()?,
            labour: self.labour.carried()?,
        })
    }
}

impl<P: Add<Output = P>> Add for ManufacturingCost<P> {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        Self {
            best_price: self.best_price + other.best_price,
            best_quality: self.best_quality + other.best_quality,
        }
    }
}

impl CostBasis {
    /// The recipe lines of `variant`, in the recipe's order.
    fn recipe(&self, variant: &Record<ProductVariant>) -> &[Record<RecipeLine>] {
        self.recipes.get(&variant.id).map_or(&[], Vec::as_slice)
    }

    /// What `element` costs when made in the environment `environment_id`, an unknown one having no machine, or why it
    /// has no cost.
    fn element_cost(&self, element: &RecipeElement, environment_id: Option<EnvironmentId>) -> ExactLineCost {
        match *element {
            RecipeElement::Material { material_id, quantity } => {
                let price = self
                    .material_prices
                    .get(&material_id)
                    .ok_or(MissingCost::MaterialWithoutOffer)?;

                Exact::from(*price.lot_price)
                    .scaled(quantity.value())
                    .checked_divided_by(price.quantity_per_lot.value())
                    .map(ManufacturingCost::same)
                    .map_err(|_| MissingCost::TooLarge)
            }
            RecipeElement::PrintedPiece {
                printed_piece_version_id,
                filament_id,
                count,
                ..
            } => {
                let price = self
                    .filament_prices
                    .get(&filament_id)
                    .ok_or(MissingCost::FilamentWithoutOffer)?;

                let profiles = self
                    .profiles
                    .get(&printed_piece_version_id)
                    .filter(|profiles| !profiles.is_empty())
                    .ok_or(MissingCost::PieceWithoutProfile)?;

                let price_per_mass = Exact::from(*price.lot_price)
                    .checked_per(Exact::from(Mass::from_grams(price.quantity_per_lot.value())))
                    .map_err(|_| MissingCost::TooLarge)?;

                let costs: Vec<(Rating, Exact<Price>)> = profiles
                    .iter()
                    .flat_map(|profile| {
                        let filament = price_per_mass
                            .clone()
                            .times(Exact::from(*profile.filament_mass))
                            .scaled(Decimal::ONE + self.loss_rate.value());

                        self.machines
                            .iter()
                            .filter(|machine| {
                                Some(machine.environment_id) == environment_id
                                    && machine.machine_model_id == profile.machine_model_id
                                    && machine.nozzle_diameter == *profile.nozzle_diameter
                            })
                            .map(move |machine| {
                                let printing = machine.hourly_cost.clone().times(Exact::from(*profile.printing_time));

                                (profile.quality, filament.clone() + printing)
                            })
                    })
                    .collect();

                let best_price = costs
                    .iter()
                    .map(|(_, cost)| cost)
                    .min()
                    .ok_or(MissingCost::NoMachineCanPrint)?;

                let (_, best_quality) = costs
                    .iter()
                    .max_by(|(quality, cost), (other_quality, other_cost)| {
                        quality.cmp(other_quality).then(other_cost.cmp(cost))
                    })
                    .ok_or(MissingCost::NoMachineCanPrint)?;

                let count = Decimal::from(*count);

                Ok(ManufacturingCost {
                    best_price: best_price.clone().scaled(count),
                    best_quality: best_quality.clone().scaled(count),
                })
            }
        }
    }

    fn line_cost(&self, element: &RecipeElement, environment_id: Option<EnvironmentId>) -> ExactLineCost {
        let cost = self.element_cost(element, environment_id)?;

        cost.clone().carried().map_err(|_| MissingCost::TooLarge)?;

        Ok(cost)
    }

    /// What each line of `variant`'s recipe costs, or why it has no cost, in the recipe's order. A line too large for a
    /// decimal has no cost.
    fn line_costs<'a>(
        &'a self,
        variant: &Record<ProductVariant>,
    ) -> impl Iterator<Item = (&'a Record<RecipeLine>, ExactLineCost)> {
        let environment_id = self
            .productions
            .get(&variant.product_version_id)
            .map(|production| production.environment_id);

        self.recipe(variant)
            .iter()
            .map(move |line| (line, self.line_cost(&line.element, environment_id)))
    }

    /// The cost of the priced lines and labour, split by what they pay for, and the number of unpriced lines.
    pub(super) fn shown_cost(&self, variant: &Record<ProductVariant>, shown_cost: ShownCost) -> ShownVariantCost {
        let zero = || Exact::from(Price::default());
        let mut unpriced_lines = 0;

        let mut split = self
            .productions
            .get(&variant.product_version_id)
            .map(|production| CostSplit {
                total: production.labour_cost.clone(),
                printing: zero(),
                materials: zero(),
                packaging: zero(),
                labour: production.labour_cost.clone(),
            });

        for (line, cost) in self.line_costs(variant) {
            let Ok(cost) = cost else {
                unpriced_lines += 1;
                continue;
            };

            let Some(split) = &mut split else { continue };

            let cost = cost.shown(shown_cost);

            let part = match line.element {
                RecipeElement::PrintedPiece { .. } => &mut split.printing,
                RecipeElement::Material { .. } if line.packaging => &mut split.packaging,
                RecipeElement::Material { .. } => &mut split.materials,
            };

            *part = part.clone() + cost.clone();
            split.total = split.total.clone() + cost;
        }

        ShownVariantCost { split, unpriced_lines }
    }

    /// What `variant` costs, its labour included.
    fn variant_cost(&self, variant: &Record<ProductVariant>) -> ProductVariantCost {
        let labour_cost = self
            .productions
            .get(&variant.product_version_id)
            .map(|production| production.labour_cost.clone());

        let line_costs: Vec<_> = self.line_costs(variant).collect();

        let manufacturing_cost = labour_cost
            .clone()
            .map(|labour_cost| {
                line_costs
                    .iter()
                    .filter_map(|(_, cost)| cost.clone().ok())
                    .fold(ManufacturingCost::same(labour_cost), Add::add)
            })
            .and_then(|cost| cost.carried().ok());

        ProductVariantCost {
            product_variant_id: variant.id,
            manufacturing_cost,
            complete: line_costs.iter().all(|(_, cost)| cost.is_ok()),
            labour_cost: labour_cost.and_then(|cost| cost.carried().ok()),
            recipe_lines: line_costs
                .into_iter()
                .map(|(line, cost)| RecipeLineCost {
                    recipe_line_id: line.id,
                    cost: cost.clone().ok().and_then(|cost| cost.carried().ok()),
                    missing: cost.err(),
                })
                .collect(),
        }
    }
}

impl<C: Connection> View<ProductVariantCost> for C {
    type Filter = ProductVariantCostFilter;

    /// The costs of the variants `filter` keeps, in the variants' order, read from one snapshot so they agree. A
    /// printed piece is costed on each available machine of its version's environment with a profile for its model and
    /// nozzle diameter, its filament's mass increased by the settings' loss rate; a material or a filament at its best
    /// offer. Fails with [`Error::IsolationLevel`] inside a transaction weaker than repeatable read.
    async fn find(&mut self, filter: ProductVariantCostFilter) -> Result<Vec<ProductVariantCost>, Error> {
        let mut transaction = self.begin_with(IsolationLevel::RepeatableRead).await?;

        let selection = transaction
            .view::<ProductVariantCost>()
            .costed_variants(filter, None)
            .await?;

        transaction.commit().await?;

        Ok(selection
            .variants
            .iter()
            .map(|variant| selection.basis.variant_cost(variant))
            .collect())
    }
}

impl<C: Connection> Handle<'_, C, ProductVariantCost, AsView> {
    /// The suggested public price for a new variant, with the given starting recipe or labour alone.
    /// Fails with [`Error::NotFound`] for an unknown recipe source. Read the version in the same snapshot.
    pub async fn preview_suggested_price(
        mut self,
        version: &Expanded<ProductVersion>,
        copy_recipe_from: Option<ProductVariantId>,
        price: Option<NonNegative<Price>>,
    ) -> Result<SuggestedPrice, Error> {
        let mut transaction = self.begin_with(IsolationLevel::RepeatableRead).await?;
        let settings = transaction.singleton::<Settings>().fetch().await?;
        let mut total = version.labour_cost();

        if let Some(source) = copy_recipe_from {
            transaction.repository::<ProductVariant>().ensure_exists(source).await?;

            let lines = transaction
                .repository::<RecipeLine>()
                .find(RecipeLineFilter::from_product_variant(source))
                .await?;

            let elements: Vec<_> = lines.iter().map(|line| line.element).collect();

            let basis = transaction
                .view::<ProductVariantCost>()
                .basis_for(&elements, &settings)
                .await?;

            for element in elements {
                let Ok(cost) = basis.line_cost(&element, Some(version.entity.environment_id)) else {
                    return Ok(SuggestedPrice::MissingCost);
                };

                total = total + cost.shown(settings.shown_cost);
            }
        }

        transaction.commit().await?;

        Ok(SuggestedPrice::new(
            total,
            version.entity.reseller_divider,
            &settings,
            price.map(|price| *price),
        ))
    }

    /// What `element` would cost in `environment_id`, using the settings, machines and offers from one snapshot.
    pub async fn preview(
        mut self,
        element: RecipeElement,
        environment_id: EnvironmentId,
    ) -> Result<RecipeCostPreview, Error> {
        let mut transaction = self.begin_with(IsolationLevel::RepeatableRead).await?;
        let settings = transaction.singleton::<Settings>().fetch().await?;

        let basis = transaction
            .view::<ProductVariantCost>()
            .basis_for(&[element], &settings)
            .await?;

        transaction.commit().await?;

        Ok(
            match basis
                .element_cost(&element, Some(environment_id))
                .and_then(|cost| cost.carried().map_err(|_| MissingCost::TooLarge))
            {
                Ok(cost) => RecipeCostPreview::Cost(cost),
                Err(reason) => RecipeCostPreview::Missing(reason),
            },
        )
    }

    /// The variants in order, with their versions and cost inputs from the same repeatable-read transaction.
    /// Supply the selected versions to include those without variants.
    pub(super) async fn costed_variants(
        mut self,
        filter: ProductVariantCostFilter,
        versions: Option<Vec<Record<Expanded<ProductVersion>>>>,
    ) -> Result<CostedVariants, Error> {
        let settings = self.singleton::<Settings>().fetch().await?;

        let variants = match filter.product_variant {
            Some(id) if !filter.current => self.repository::<ProductVariant>().fetch_many(&[id]).await?,
            _ => {
                self.repository::<ProductVariant>()
                    .find(ProductVariantFilter {
                        current: filter.current,
                        product_version: filter.product_version,
                        ..ProductVariantFilter::default()
                    })
                    .await?
            }
        };

        let variants: Vec<Record<ProductVariant>> = variants
            .into_iter()
            .filter(|variant| filter.product_variant.is_none_or(|id| variant.id == id))
            .filter(|variant| filter.product_version.is_none_or(|id| variant.product_version_id == id))
            .collect();

        let versions = if let Some(versions) = versions {
            versions
        } else {
            let ids: Vec<_> = variants.iter().map(|variant| variant.product_version_id).collect();

            self.repository::<ProductVersion>().expand().fetch_many(&ids).await?
        };

        let lines = self
            .repository::<RecipeLine>()
            .find(RecipeLineFilter {
                current: filter.current,
                product_variant: filter.product_variant,
                product_version: filter.product_version,
            })
            .await?;

        let elements: Vec<_> = lines.iter().map(|line| line.element).collect();
        let mut basis = self.basis_for(&elements, &settings).await?;

        for version in &versions {
            basis.productions.insert(
                version.id,
                Production {
                    environment_id: version.entity.environment_id,
                    labour_cost: version.labour_cost(),
                },
            );
        }
        for line in lines {
            basis.recipes.entry(line.product_variant_id).or_default().push(line);
        }

        Ok(CostedVariants {
            variants,
            versions,
            basis,
            settings,
        })
    }

    async fn basis_for(mut self, elements: &[RecipeElement], settings: &Settings) -> Result<CostBasis, Error> {
        let mut profiles = HashMap::new();
        let mut filament_ids = Vec::new();
        let mut material_ids = Vec::new();

        for &element in elements {
            match element {
                RecipeElement::PrintedPiece {
                    printed_piece_version_id,
                    filament_id,
                    ..
                } => {
                    filament_ids.push(filament_id);

                    if let Entry::Vacant(entry) = profiles.entry(printed_piece_version_id) {
                        let version_profiles = self
                            .repository::<PrintProfile>()
                            .find(PrintProfileFilter::from_printed_piece_version(printed_piece_version_id))
                            .await?;

                        entry.insert(version_profiles.into_iter().map(|profile| profile.data).collect());
                    }
                }
                RecipeElement::Material { material_id, .. } => material_ids.push(material_id),
            }
        }

        let filament_prices = self
            .repository::<Filament>()
            .expand()
            .fetch_many(&filament_ids)
            .await?
            .into_iter()
            .filter_map(|filament| Some((filament.id, filament.metadata.best_price()?)))
            .collect();

        let material_prices = self
            .repository::<Material>()
            .expand()
            .fetch_many(&material_ids)
            .await?
            .into_iter()
            .filter_map(|material| Some((material.id, material.metadata.best_price()?)))
            .collect();

        let machines = self
            .repository::<Machine>()
            .expand()
            .find(MachineFilter::default())
            .await?
            .into_iter()
            .filter(|machine| machine.entity.state == MachineState::Available)
            .filter_map(|machine| {
                Some(AvailableMachine {
                    environment_id: machine.entity.environment_id,
                    machine_model_id: machine.entity.machine_model_id,
                    nozzle_diameter: *machine.entity.nozzle_diameter,
                    hourly_cost: machine.hourly_cost(settings.overhead_rate).ok()?,
                })
            })
            .collect();

        Ok(CostBasis {
            recipes: HashMap::new(),
            loss_rate: settings.loss_rate,
            machines,
            profiles,
            filament_prices,
            material_prices,
            productions: HashMap::new(),
        })
    }
}

#[cfg(test)]
mod tests {
    use acebau_unit::Time;
    use rust_decimal::dec;
    use sqlx::PgPool;

    use super::*;
    use crate::{
        Database,
        models::{NewProductVariant, PrintedPieceId, Product},
        testing::{first_version, product, store_environment},
        types::{Positive, Sku},
    };

    const WORKSHOP: EnvironmentId = EnvironmentId(1);
    const ANNEX: EnvironmentId = EnvironmentId(2);
    const VERSION: ProductVersionId = ProductVersionId(1);
    const VARIANT: ProductVariantId = ProductVariantId(1);
    const PIECE_VERSION: PrintedPieceVersionId = PrintedPieceVersionId(1);
    const FILAMENT: FilamentId = FilamentId(1);
    const CABLE: MaterialId = MaterialId(1);
    const BOX: MaterialId = MaterialId(2);

    fn unit_price(lot_price: Decimal, quantity_per_lot: Decimal) -> UnitPrice {
        UnitPrice {
            lot_price: NonNegative::new(Price::from_euros(lot_price)).unwrap(),
            quantity_per_lot: Positive::new(Scalar::from_number(quantity_per_lot)).unwrap(),
        }
    }

    /// A machine of the workshop and of the machine model `machine_model`, with a nozzle of `nozzle` µm, costing
    /// `hourly_cost` € an hour.
    fn machine(machine_model: i64, nozzle: u32, hourly_cost: Decimal) -> AvailableMachine {
        AvailableMachine {
            environment_id: WORKSHOP,
            machine_model_id: MachineModelId(machine_model),
            nozzle_diameter: Length::from_micrometres(nozzle),
            hourly_cost: Exact::from(PricePerTime::from_euros_per_hour(hourly_cost)),
        }
    }

    /// A profile of the machine model `machine_model` with a 0.4 mm nozzle, printing one piece of `mass` g in `hours`
    /// hours, rated `quality`.
    fn profile(machine_model: i64, mass: u32, hours: u32, quality: i16) -> PrintProfile {
        PrintProfile {
            printed_piece_version_id: PIECE_VERSION,
            machine_model_id: MachineModelId(machine_model),
            nozzle_diameter: Positive::new(Length::from_micrometres(400)).unwrap(),
            printing_time: Positive::new(Time::from_hours(hours)).unwrap(),
            filament_mass: Positive::new(Mass::from_grams(mass)).unwrap(),
            pieces_per_plate: Positive::new(1).unwrap(),
            quality: Rating::new(quality).unwrap(),
        }
    }

    fn variant() -> Record<ProductVariant> {
        Record {
            id: VARIANT,
            data: ProductVariant {
                product_version_id: VERSION,
                values: Vec::new(),
                sku: Sku::new("LAM-NIM").unwrap(),
                photo_file_id: None,
                price: None,
                length: None,
                width: None,
                height: None,
                weight: None,
                archived: false,
            },
        }
    }

    fn line(id: i64, element: RecipeElement) -> Record<RecipeLine> {
        Record {
            id: RecipeLineId(id),
            data: RecipeLine {
                product_variant_id: VARIANT,
                element,
                packaging: false,
            },
        }
    }

    fn pieces(count: i32) -> RecipeElement {
        RecipeElement::PrintedPiece {
            printed_piece_id: PrintedPieceId(1),
            printed_piece_version_id: PIECE_VERSION,
            filament_id: FILAMENT,
            count: Positive::new(count).unwrap(),
        }
    }

    fn material(material_id: MaterialId, quantity: Decimal) -> RecipeElement {
        RecipeElement::Material {
            material_id,
            quantity: Positive::new(Scalar::from_number(quantity)).unwrap(),
        }
    }

    fn cost(best_price: Decimal, best_quality: Decimal) -> Option<ManufacturingCost> {
        Some(ManufacturingCost {
            best_price: Price::from_euros(best_price),
            best_quality: Price::from_euros(best_quality),
        })
    }

    /// A filament at 20 € a spool, a cable at 12.90 € for 10 m and boxes at 3 € for 10, a loss rate of 5 %, 30 minutes
    /// of labour at 20 € an hour in the workshop, a piece printing as 100 g in 2 h rated 3 stars on the model 1, and as
    /// 80 g in 3 h rated 5 stars on the model 2, four machines in the workshop and a cheaper one in the annex, for the
    /// variant made of `lines`.
    fn basis(lines: &[Record<RecipeLine>]) -> CostBasis {
        CostBasis {
            recipes: HashMap::from([(VARIANT, lines.to_vec())]),
            loss_rate: NonNegative::new(Scalar::from_number(dec!(0.05))).unwrap(),
            machines: vec![
                machine(1, 400, dec!(1)),
                machine(2, 400, dec!(1)),
                machine(2, 400, dec!(1.2)),
                // Cheaper, but with a nozzle no profile is for.
                machine(1, 600, dec!(0.1)),
                // Cheaper, but in another environment.
                AvailableMachine {
                    environment_id: ANNEX,
                    ..machine(1, 400, dec!(0.1))
                },
            ],
            profiles: HashMap::from([(PIECE_VERSION, vec![profile(1, 100, 2, 3), profile(2, 80, 3, 5)])]),
            filament_prices: HashMap::from([(FILAMENT, unit_price(dec!(20), dec!(1000)))]),
            material_prices: HashMap::from([
                (CABLE, unit_price(dec!(12.90), dec!(10))),
                (BOX, unit_price(dec!(3), dec!(10))),
            ]),
            productions: HashMap::from([(
                VERSION,
                Production {
                    environment_id: WORKSHOP,
                    labour_cost: Exact::from(Price::from_euros(10)),
                },
            )]),
        }
    }

    #[test]
    fn a_piece_costs_its_filament_with_its_loss_and_its_printing_time_on_each_machine_of_its_environment() {
        let basis = basis(&[]);

        // On the model 1: 100 g × 0.02 €/g × 1.05 + 2 h × 1 €/h = 4.1 €. On the model 2: 80 g × 0.02 €/g × 1.05
        // + 3 h × 1 €/h = 4.68 €, or 5.28 € on the dearer machine.
        assert_eq!(
            basis.element_cost(&pieces(1), Some(WORKSHOP)),
            Ok(ManufacturingCost {
                best_price: Exact::from(Price::from_euros(dec!(4.1))),
                best_quality: Exact::from(Price::from_euros(dec!(4.68))),
            })
        );
        assert_eq!(
            basis.element_cost(&pieces(2), Some(WORKSHOP)),
            Ok(ManufacturingCost {
                best_price: Exact::from(Price::from_euros(dec!(8.2))),
                best_quality: Exact::from(Price::from_euros(dec!(9.36))),
            })
        );
        // Only on the model 1 in the annex: 100 g × 0.02 €/g × 1.05 + 2 h × 0.1 €/h = 2.3 €.
        assert_eq!(
            basis.element_cost(&pieces(1), Some(ANNEX)),
            Ok(ManufacturingCost::same(Exact::from(Price::from_euros(dec!(2.3)))))
        );

        for environment_id in [Some(EnvironmentId(3)), None] {
            assert_eq!(
                basis.element_cost(&pieces(1), environment_id),
                Err(MissingCost::NoMachineCanPrint)
            );
        }
    }

    #[test]
    fn a_variant_adds_its_lines_and_its_labour() {
        let lines = [
            line(1, pieces(2)),
            line(2, material(CABLE, dec!(1.5))),
            line(3, material(BOX, dec!(1))),
        ];

        assert_eq!(
            basis(&lines).variant_cost(&variant()),
            ProductVariantCost {
                product_variant_id: VARIANT,
                // 8.2 + 1.935 + 0.3 + 10 and 9.36 + 1.935 + 0.3 + 10.
                manufacturing_cost: cost(dec!(20.435), dec!(21.595)),
                complete: true,
                labour_cost: Some(Price::from_euros(10)),
                recipe_lines: vec![
                    RecipeLineCost {
                        recipe_line_id: RecipeLineId(1),
                        cost: cost(dec!(8.2), dec!(9.36)),
                        missing: None,
                    },
                    RecipeLineCost {
                        recipe_line_id: RecipeLineId(2),
                        cost: cost(dec!(1.935), dec!(1.935)),
                        missing: None,
                    },
                    RecipeLineCost {
                        recipe_line_id: RecipeLineId(3),
                        cost: cost(dec!(0.3), dec!(0.3)),
                        missing: None,
                    },
                ],
            }
        );
    }

    #[test]
    fn costs_are_carried_only_once_added_up() {
        let lines = [line(1, material(CABLE, dec!(1))), line(2, material(CABLE, dec!(1)))];
        let mut basis = basis(&lines);

        basis.material_prices.insert(CABLE, unit_price(dec!(10), dec!(3)));
        basis.productions.get_mut(&VERSION).unwrap().labour_cost = Exact::from(Price::from_euros(0));

        let variant_cost = basis.variant_cost(&variant());

        assert_eq!(
            variant_cost.recipe_lines[0].cost.map(|cost| cost.best_price),
            Some(Price::from_euros(dec!(3.3333333333)))
        );
        assert_eq!(
            variant_cost.manufacturing_cost.map(|cost| cost.best_price),
            Some(Price::from_euros(dec!(6.6666666667)))
        );
    }

    #[test]
    fn a_variant_adds_up_the_lines_that_have_a_cost_and_tells_why_the_others_have_none() {
        let lines = [line(1, pieces(1)), line(2, material(CABLE, dec!(1.5)))];

        let mut unpriced_material = basis(&lines);
        unpriced_material.material_prices.clear();

        let mut huge_material = basis(&lines);
        huge_material
            .material_prices
            .insert(CABLE, unit_price(Decimal::MAX, dec!(1)));

        let mut unpriced_filament = basis(&lines);
        unpriced_filament.filament_prices.clear();

        let mut unprofiled = basis(&lines);
        unprofiled.profiles.insert(PIECE_VERSION, Vec::new());

        let mut unprintable = basis(&lines);
        unprintable
            .machines
            .retain(|machine| machine.nozzle_diameter != Length::from_micrometres(400));

        let mut elsewhere = basis(&lines);
        elsewhere.productions.get_mut(&VERSION).unwrap().environment_id = EnvironmentId(3);

        // The piece, 4.1 € or 4.68 €, and the labour; or the cable, 1.935 €, and the labour.
        let without_cable = (1, cost(dec!(14.1), dec!(14.68)));
        let without_piece = (0, cost(dec!(11.935), dec!(11.935)));

        for (basis, missing, (missing_line, manufacturing_cost)) in [
            (unpriced_material, MissingCost::MaterialWithoutOffer, without_cable),
            (huge_material, MissingCost::TooLarge, without_cable),
            (unpriced_filament, MissingCost::FilamentWithoutOffer, without_piece),
            (unprofiled, MissingCost::PieceWithoutProfile, without_piece),
            (unprintable, MissingCost::NoMachineCanPrint, without_piece),
            (elsewhere, MissingCost::NoMachineCanPrint, without_piece),
        ] {
            let variant_cost = basis.variant_cost(&variant());
            let shown = basis.shown_cost(&variant(), ShownCost::BestQuality);

            assert_eq!(
                (variant_cost.manufacturing_cost, variant_cost.complete),
                (manufacturing_cost, false),
                "{missing:?}"
            );
            assert_eq!(
                shown
                    .split
                    .and_then(|split| split.carried().ok())
                    .map(|split| split.total),
                manufacturing_cost.map(|cost| cost.best_quality)
            );
            assert_eq!(shown.unpriced_lines, 1);

            for (index, line) in variant_cost.recipe_lines.iter().enumerate() {
                let without_cost = index == missing_line;

                assert_eq!(
                    (line.cost.is_none(), line.missing),
                    (without_cost, without_cost.then_some(missing)),
                    "{missing:?}"
                );
            }
        }
    }

    #[test]
    fn a_split_gives_each_line_to_its_part_at_the_cost_shown_and_adds_up_to_it() {
        let mut packaging = line(3, material(BOX, dec!(1)));
        packaging.data.packaging = true;

        let lines = [line(1, pieces(2)), line(2, material(CABLE, dec!(1.5))), packaging];
        let basis = basis(&lines);

        let split = |shown_cost| {
            let shown = basis.shown_cost(&variant(), shown_cost);

            shown.split.unwrap().carried().unwrap()
        };

        assert_eq!(
            split(ShownCost::BestQuality),
            CostSplit {
                total: Price::from_euros(dec!(21.595)),
                printing: Price::from_euros(dec!(9.36)),
                materials: Price::from_euros(dec!(1.935)),
                packaging: Price::from_euros(dec!(0.3)),
                labour: Price::from_euros(10),
            }
        );
        assert_eq!(
            (split(ShownCost::BestPrice).printing, split(ShownCost::BestPrice).total),
            (Price::from_euros(dec!(8.2)), Price::from_euros(dec!(20.435)))
        );

        for shown_cost in [ShownCost::BestPrice, ShownCost::BestQuality] {
            assert_eq!(
                Some(split(shown_cost).total),
                basis
                    .variant_cost(&variant())
                    .manufacturing_cost
                    .map(|cost| cost.shown(shown_cost))
            );
        }
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn finds_the_costs_of_every_variant_of_a_version_or_of_a_variant(pool: PgPool) {
        let mut database = Database::from(pool);
        let lamp = database.repository::<Product>().insert(&product("Lamp")).await.unwrap();
        let workshop = store_environment(&mut database, "Workshop").await;
        let mut variant_ids = Vec::new();

        for _ in 0..2 {
            let version = database
                .repository::<ProductVersion>()
                .insert(&(lamp.id, first_version(workshop)))
                .await
                .unwrap();

            let variant = database
                .repository::<ProductVariant>()
                .insert(&(
                    version.id,
                    NewProductVariant {
                        values: Vec::new(),
                        photo_file_id: None,
                        price: None,
                        length: None,
                        width: None,
                        height: None,
                        weight: None,
                        copy_recipe_from: None,
                        sku: Some(Sku::new("DESK").unwrap()),
                    },
                ))
                .await
                .unwrap();

            variant_ids.push((version.id, variant.id));
        }

        let [(_, first), (second_version, second)] = variant_ids[..] else {
            unreachable!()
        };

        // An hour of labour at 20 € an hour, and an empty recipe.
        let labour_only = |product_variant_id| ProductVariantCost {
            product_variant_id,
            manufacturing_cost: cost(dec!(20), dec!(20)),
            complete: true,
            labour_cost: Some(Price::from_euros(20)),
            recipe_lines: Vec::new(),
        };

        assert_eq!(
            database.view::<ProductVariantCost>().fetch_all().await.unwrap(),
            [labour_only(first), labour_only(second)]
        );
        assert_eq!(
            database
                .view::<ProductVariantCost>()
                .find(ProductVariantCostFilter::from_product_version(second_version))
                .await
                .unwrap(),
            [labour_only(second)]
        );
        assert_eq!(
            database
                .view::<ProductVariantCost>()
                .find(ProductVariantCostFilter::from_product_variant(first))
                .await
                .unwrap(),
            [labour_only(first)]
        );

        let mut transaction = database.begin().await.unwrap();

        assert!(matches!(
            transaction.view::<ProductVariantCost>().fetch_all().await,
            Err(Error::IsolationLevel { .. })
        ));
    }
}
