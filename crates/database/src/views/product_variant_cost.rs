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
        Environment, EnvironmentId, Filament, FilamentId, Machine, MachineFilter, MachineModelId, MachineState,
        Material, MaterialId, PrintProfile, PrintProfileFilter, PrintedPieceVersionId, ProductVariant,
        ProductVariantFilter, ProductVariantId, ProductVersion, ProductVersionId, RecipeElement, RecipeLine,
        RecipeLineFilter, RecipeLineId, Settings, ShownCost, UnitPrice,
    },
    types::{NonNegative, Rating},
};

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

/// What a line of a variant's recipe costs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct RecipeLineCost {
    pub recipe_line_id: RecipeLineId,
    /// What the line's element costs, its count or quantity included; none while its material or filament has no
    /// offer, or no available machine of its version's environment has a profile for its piece, or when too large to
    /// be calculated.
    #[cfg_attr(feature = "utoipa", schema(required = true))]
    pub cost: Option<ManufacturingCost>,
}

/// What a variant costs to make, excluding VAT.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct ProductVariantCost {
    pub product_variant_id: ProductVariantId,
    /// Its recipe lines and its labour; none until each line has a cost, or when too large to be calculated.
    #[cfg_attr(feature = "utoipa", schema(required = true))]
    pub manufacturing_cost: Option<ManufacturingCost>,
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

/// What the costs of variants' recipe lines and labour are calculated from.
#[derive(Debug)]
pub(crate) struct CostBasis {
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

    /// What `element` costs when made in the environment `environment_id`; none while its material or filament has no
    /// offer, or no available machine of that environment has a profile for its piece.
    fn element_cost(
        &self,
        element: &RecipeElement,
        environment_id: EnvironmentId,
    ) -> Option<ManufacturingCost<Exact<Price>>> {
        match *element {
            RecipeElement::Material { material_id, quantity } => {
                let price = self.material_prices.get(&material_id)?;

                Exact::from(*price.lot_price)
                    .scaled(quantity.value())
                    .checked_divided_by(price.quantity_per_lot.value())
                    .ok()
                    .map(ManufacturingCost::same)
            }
            RecipeElement::PrintedPiece {
                printed_piece_version_id,
                filament_id,
                count,
                ..
            } => {
                let price = self.filament_prices.get(&filament_id)?;

                let price_per_mass = Exact::from(*price.lot_price)
                    .checked_per(Exact::from(Mass::from_grams(price.quantity_per_lot.value())))
                    .ok()?;

                let costs: Vec<(Rating, Exact<Price>)> = self
                    .profiles
                    .get(&printed_piece_version_id)?
                    .iter()
                    .flat_map(|profile| {
                        let filament = price_per_mass
                            .clone()
                            .times(Exact::from(*profile.filament_mass))
                            .scaled(Decimal::ONE + self.loss_rate.value());

                        self.machines
                            .iter()
                            .filter(|machine| {
                                machine.environment_id == environment_id
                                    && machine.machine_model_id == profile.machine_model_id
                                    && machine.nozzle_diameter == *profile.nozzle_diameter
                            })
                            .map(move |machine| {
                                let printing = machine.hourly_cost.clone().times(Exact::from(*profile.printing_time));

                                (profile.quality, filament.clone() + printing)
                            })
                    })
                    .collect();

                let best_price = costs.iter().map(|(_, cost)| cost).min()?;

                let (_, best_quality) = costs.iter().max_by(|(quality, cost), (other_quality, other_cost)| {
                    quality.cmp(other_quality).then(other_cost.cmp(cost))
                })?;

                let count = Decimal::from(*count);

                Some(ManufacturingCost {
                    best_price: best_price.clone().scaled(count),
                    best_quality: best_quality.clone().scaled(count),
                })
            }
        }
    }

    /// The cost `shown_cost` picks of `variant`, split between its printed pieces, its other materials, its packaging
    /// and its labour; none until each line of its recipe has a cost.
    pub(crate) fn cost_split(
        &self,
        variant: &Record<ProductVariant>,
        shown_cost: ShownCost,
    ) -> Option<CostSplit<Exact<Price>>> {
        let zero = || Exact::from(Price::default());
        let production = self.productions.get(&variant.product_version_id)?;
        let labour = production.labour_cost.clone();

        let mut split = CostSplit {
            total: labour.clone(),
            printing: zero(),
            materials: zero(),
            packaging: zero(),
            labour,
        };

        for line in self.recipe(variant) {
            let cost = self
                .element_cost(&line.element, production.environment_id)?
                .shown(shown_cost);

            let part = match line.element {
                RecipeElement::PrintedPiece { .. } => &mut split.printing,
                RecipeElement::Material { .. } if line.packaging => &mut split.packaging,
                RecipeElement::Material { .. } => &mut split.materials,
            };

            *part = part.clone() + cost.clone();
            split.total = split.total.clone() + cost;
        }

        Some(split)
    }

    /// What `variant` costs, its labour included.
    fn variant_cost(&self, variant: &Record<ProductVariant>) -> ProductVariantCost {
        let production = self.productions.get(&variant.product_version_id);
        let labour_cost = production.map(|production| &production.labour_cost);

        let line_costs: Vec<(RecipeLineId, Option<ManufacturingCost<Exact<Price>>>)> = self
            .recipe(variant)
            .iter()
            .map(|line| {
                let cost =
                    production.and_then(|production| self.element_cost(&line.element, production.environment_id));

                (line.id, cost)
            })
            .collect();

        let manufacturing_cost = line_costs
            .iter()
            .map(|(_, cost)| cost.clone())
            .chain([labour_cost.cloned().map(ManufacturingCost::same)])
            .collect::<Option<Vec<_>>>()
            .and_then(|costs| costs.into_iter().reduce(Add::add))
            .and_then(|cost| cost.carried().ok());

        ProductVariantCost {
            product_variant_id: variant.id,
            manufacturing_cost,
            labour_cost: labour_cost.and_then(|cost| cost.clone().carried().ok()),
            recipe_lines: line_costs
                .into_iter()
                .map(|(recipe_line_id, cost)| RecipeLineCost {
                    recipe_line_id,
                    cost: cost.and_then(|cost| cost.carried().ok()),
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
        let settings = transaction.singleton::<Settings>().fetch().await?;

        let (variants, basis) = transaction
            .view::<ProductVariantCost>()
            .costed_variants(filter, &settings)
            .await?;

        transaction.commit().await?;

        Ok(variants.iter().map(|variant| basis.variant_cost(variant)).collect())
    }
}

impl<C: Connection> Handle<'_, C, ProductVariantCost, AsView> {
    /// The variants `filter` keeps, in their order, and what their costs are calculated from with `settings`. Read
    /// them in one repeatable-read transaction so they agree.
    pub(crate) async fn costed_variants(
        mut self,
        filter: ProductVariantCostFilter,
        settings: &Settings,
    ) -> Result<(Vec<Record<ProductVariant>>, CostBasis), Error> {
        let variants = match filter.product_variant {
            Some(id) => self.repository::<ProductVariant>().fetch_many(&[id]).await?,
            None => {
                self.repository::<ProductVariant>()
                    .find(ProductVariantFilter {
                        product_version: filter.product_version,
                        ..ProductVariantFilter::default()
                    })
                    .await?
            }
        };

        let variants: Vec<Record<ProductVariant>> = variants
            .into_iter()
            .filter(|variant| filter.product_version.is_none_or(|id| variant.product_version_id == id))
            .collect();

        let version_ids: Vec<ProductVersionId> = variants.iter().map(|variant| variant.product_version_id).collect();
        let versions = self.repository::<ProductVersion>().fetch_many(&version_ids).await?;
        let lines = self
            .repository::<RecipeLine>()
            .find(RecipeLineFilter {
                product_variant: filter.product_variant,
                product_version: filter.product_version,
            })
            .await?;

        let mut profiles = HashMap::new();
        let mut filament_ids = Vec::new();
        let mut material_ids = Vec::new();

        for line in &lines {
            match line.element {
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
            .repository::<Expanded<Filament>>()
            .fetch_many(&filament_ids)
            .await?
            .into_iter()
            .filter_map(|filament| Some((filament.id, filament.metadata.best_price()?)))
            .collect();

        let material_prices = self
            .repository::<Expanded<Material>>()
            .fetch_many(&material_ids)
            .await?
            .into_iter()
            .filter_map(|material| Some((material.id, material.metadata.best_price()?)))
            .collect();

        let machines = self
            .repository::<Expanded<Machine>>()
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

        let environment_ids: Vec<_> = versions.iter().map(|version| version.environment_id).collect();

        let labour_rates_by_environment: HashMap<_, _> = self
            .repository::<Environment>()
            .fetch_many(&environment_ids)
            .await?
            .into_iter()
            .map(|environment| (environment.id, environment.labour_rate))
            .collect();

        let productions = versions
            .iter()
            .filter_map(|version| {
                let labour_rate = labour_rates_by_environment.get(&version.environment_id)?;

                let production = Production {
                    environment_id: version.environment_id,
                    labour_cost: Exact::from(**labour_rate).times(Exact::from(*version.labour_time)),
                };

                Some((version.id, production))
            })
            .collect();

        let mut recipes: HashMap<ProductVariantId, Vec<Record<RecipeLine>>> = HashMap::new();

        for line in lines {
            recipes.entry(line.product_variant_id).or_default().push(line);
        }

        let basis = CostBasis {
            recipes,
            loss_rate: settings.loss_rate,
            machines,
            profiles,
            filament_prices,
            material_prices,
            productions,
        };

        Ok((variants, basis))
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
            basis.element_cost(&pieces(1), WORKSHOP),
            Some(ManufacturingCost {
                best_price: Exact::from(Price::from_euros(dec!(4.1))),
                best_quality: Exact::from(Price::from_euros(dec!(4.68))),
            })
        );
        assert_eq!(
            basis.element_cost(&pieces(2), WORKSHOP),
            Some(ManufacturingCost {
                best_price: Exact::from(Price::from_euros(dec!(8.2))),
                best_quality: Exact::from(Price::from_euros(dec!(9.36))),
            })
        );
        // Only on the model 1 in the annex: 100 g × 0.02 €/g × 1.05 + 2 h × 0.1 €/h = 2.3 €.
        assert_eq!(
            basis.element_cost(&pieces(1), ANNEX),
            Some(ManufacturingCost::same(Exact::from(Price::from_euros(dec!(2.3)))))
        );
        assert_eq!(basis.element_cost(&pieces(1), EnvironmentId(3)), None);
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
                labour_cost: Some(Price::from_euros(10)),
                recipe_lines: vec![
                    RecipeLineCost {
                        recipe_line_id: RecipeLineId(1),
                        cost: cost(dec!(8.2), dec!(9.36)),
                    },
                    RecipeLineCost {
                        recipe_line_id: RecipeLineId(2),
                        cost: cost(dec!(1.935), dec!(1.935)),
                    },
                    RecipeLineCost {
                        recipe_line_id: RecipeLineId(3),
                        cost: cost(dec!(0.3), dec!(0.3)),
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
    fn a_variant_has_no_cost_until_each_line_has_one() {
        let lines = [line(1, pieces(1)), line(2, material(CABLE, dec!(1.5)))];

        let mut unpriced = basis(&lines);
        unpriced.material_prices.clear();

        let mut unprintable = basis(&lines);
        unprintable
            .machines
            .retain(|machine| machine.nozzle_diameter != Length::from_micrometres(400));

        let mut elsewhere = basis(&lines);
        elsewhere.productions.get_mut(&VERSION).unwrap().environment_id = EnvironmentId(3);

        for (basis, unknown_line) in [(unpriced, 1), (unprintable, 0), (elsewhere, 0)] {
            let variant_cost = basis.variant_cost(&variant());

            assert_eq!(variant_cost.manufacturing_cost, None);
            assert_eq!(basis.cost_split(&variant(), ShownCost::BestQuality), None);

            for (index, line) in variant_cost.recipe_lines.iter().enumerate() {
                assert_eq!(line.cost.is_none(), index == unknown_line, "{basis:?}");
            }
        }
    }

    #[test]
    fn a_split_gives_each_line_to_its_part_at_the_cost_shown_and_adds_up_to_it() {
        let mut packaging = line(3, material(BOX, dec!(1)));
        packaging.data.packaging = true;

        let lines = [line(1, pieces(2)), line(2, material(CABLE, dec!(1.5))), packaging];
        let basis = basis(&lines);
        let split = |shown_cost| basis.cost_split(&variant(), shown_cost).unwrap().carried().unwrap();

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
