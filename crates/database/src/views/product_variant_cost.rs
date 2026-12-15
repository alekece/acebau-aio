//! What product variants cost to make, from their recipes, the current best offers and the machines able to print
//! their pieces.

use std::{
    collections::{HashMap, hash_map::Entry},
    ops::Add,
};

use acebau_unit::{Decimal, Exact, InexactError, Length, Mass, Price, PricePerTime, Scalar};
#[cfg(feature = "serde")]
use serde::Serialize;

use crate::{
    Connection, Error, Expanded, IsolationLevel, Record, View,
    models::{
        Environment, Filament, FilamentId, Machine, MachineFilter, MachineModelId, MachineState, Material, MaterialId,
        PrintProfile, PrintProfileFilter, PrintedPieceVersionId, ProductVariant, ProductVariantFilter,
        ProductVariantId, ProductVersion, ProductVersionId, RecipeElement, RecipeLine, RecipeLineFilter, RecipeLineId,
        Settings, UnitPrice,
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
    /// offer, or no available machine has a profile for its piece, or when too large to be calculated.
    #[cfg_attr(feature = "utoipa", schema(required = true))]
    pub cost: Option<ManufacturingCost>,
}

/// What a variant costs to make, excluding VAT.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct ProductVariantCost {
    pub product_variant_id: ProductVariantId,
    /// Its recipe lines and its labour; none until each of them has a cost, or when too large to be calculated.
    #[cfg_attr(feature = "utoipa", schema(required = true))]
    pub manufacturing_cost: Option<ManufacturingCost>,
    /// Its version's labour time at the labour rate of the version's environment; none until the version has both.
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

/// An available machine, as a profile picks it: its machine model, its nozzle diameter and its exact hourly cost.
#[derive(Debug)]
struct AvailableMachine {
    machine_model_id: MachineModelId,
    nozzle_diameter: Length,
    hourly_cost: Exact<PricePerTime>,
}

/// What the costs of variants' recipe lines and labour are calculated from.
#[derive(Debug)]
struct CostBasis {
    /// The share a filament's mass is increased by for the filament lost while printing.
    loss_rate: NonNegative<Scalar>,
    machines: Vec<AvailableMachine>,
    /// The print profiles of each printed piece version the recipes use.
    profiles: HashMap<PrintedPieceVersionId, Vec<PrintProfile>>,
    /// The best offer of each filament the recipes use that has offers.
    filament_prices: HashMap<FilamentId, UnitPrice>,
    /// The best offer of each material the recipes use that has offers.
    material_prices: HashMap<MaterialId, UnitPrice>,
    /// The labour time of each version that has one and an environment, at its environment's labour rate.
    labour_costs_by_version: HashMap<ProductVersionId, Exact<Price>>,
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

impl<P: Clone> ManufacturingCost<P> {
    /// `cost` both at best price and at best quality, for what does not depend on a profile.
    fn same(cost: P) -> Self {
        Self {
            best_price: cost.clone(),
            best_quality: cost,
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
    /// What `element` costs; none while its material or filament has no offer, or no available machine has a profile
    /// for its piece.
    fn element_cost(&self, element: &RecipeElement) -> Option<ManufacturingCost<Exact<Price>>> {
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
                    .checked_per(Exact::from(Mass::new(price.quantity_per_lot.value())))
                    .ok()?;

                let costs: Vec<(Rating, Exact<Price>)> = self
                    .profiles
                    .get(&printed_piece_version_id)?
                    .iter()
                    .flat_map(|profile| {
                        let filament = price_per_mass
                            .clone()
                            .over(Exact::from(*profile.filament_mass))
                            .scaled(Decimal::ONE + self.loss_rate.value());

                        self.machines
                            .iter()
                            .filter(|machine| {
                                machine.machine_model_id == profile.machine_model_id
                                    && machine.nozzle_diameter == *profile.nozzle_diameter
                            })
                            .map(move |machine| {
                                let printing = machine.hourly_cost.clone().over(Exact::from(*profile.printing_time));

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

    /// What `variant`, made of `lines`, costs, its labour included.
    fn variant_cost(&self, variant: &Record<ProductVariant>, lines: &[Record<RecipeLine>]) -> ProductVariantCost {
        let labour_cost = self.labour_costs_by_version.get(&variant.product_version_id);

        let line_costs: Vec<(RecipeLineId, Option<ManufacturingCost<Exact<Price>>>)> = lines
            .iter()
            .map(|line| (line.id, self.element_cost(&line.element)))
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
    /// printed piece is costed on each available machine with a profile for its model and nozzle diameter, its
    /// filament's mass increased by the settings' loss rate; a material or a filament at its best offer. Fails with
    /// [`Error::IsolationLevel`] inside a transaction weaker than repeatable read.
    async fn find(&mut self, filter: ProductVariantCostFilter) -> Result<Vec<ProductVariantCost>, Error> {
        let mut transaction = self.begin_with(IsolationLevel::RepeatableRead).await?;

        let variants = match filter.product_variant {
            Some(id) => transaction.repository::<ProductVariant>().fetch_many(&[id]).await?,
            None => {
                transaction
                    .repository::<ProductVariant>()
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
        let versions = transaction
            .repository::<ProductVersion>()
            .fetch_many(&version_ids)
            .await?;
        let settings = transaction.singleton::<Settings>().fetch().await?;
        let lines = transaction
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
                        let version_profiles = transaction
                            .repository::<PrintProfile>()
                            .find(PrintProfileFilter::from_printed_piece_version(printed_piece_version_id))
                            .await?;

                        entry.insert(version_profiles.into_iter().map(|profile| profile.data).collect());
                    }
                }
                RecipeElement::Material { material_id, .. } => material_ids.push(material_id),
            }
        }

        let filament_prices = transaction
            .repository::<Expanded<Filament>>()
            .fetch_many(&filament_ids)
            .await?
            .into_iter()
            .filter_map(|filament| Some((filament.id, filament.metadata.best_price()?)))
            .collect();

        let material_prices = transaction
            .repository::<Expanded<Material>>()
            .fetch_many(&material_ids)
            .await?
            .into_iter()
            .filter_map(|material| Some((material.id, material.metadata.best_price()?)))
            .collect();

        let machines = transaction
            .repository::<Expanded<Machine>>()
            .find(MachineFilter::default())
            .await?
            .into_iter()
            .filter(|machine| machine.entity.state == MachineState::Available)
            .filter_map(|machine| {
                Some(AvailableMachine {
                    machine_model_id: machine.entity.machine_model_id,
                    nozzle_diameter: *machine.entity.nozzle_diameter,
                    hourly_cost: machine.hourly_cost(settings.overhead_rate).ok()?,
                })
            })
            .collect();

        let environment_ids: Vec<_> = versions.iter().filter_map(|version| version.environment_id).collect();

        let labour_rates_by_environment: HashMap<_, _> = transaction
            .repository::<Environment>()
            .fetch_many(&environment_ids)
            .await?
            .into_iter()
            .map(|environment| (environment.id, environment.labour_rate))
            .collect();

        let labour_costs_by_version = versions
            .iter()
            .filter_map(|version| {
                let labour_rate = labour_rates_by_environment.get(&version.environment_id?)?;

                Some((
                    version.id,
                    Exact::from(**labour_rate).over(Exact::from(*version.labour_time?)),
                ))
            })
            .collect();

        transaction.commit().await?;

        let basis = CostBasis {
            loss_rate: settings.loss_rate,
            machines,
            profiles,
            filament_prices,
            material_prices,
            labour_costs_by_version,
        };

        let mut recipes: HashMap<ProductVariantId, Vec<Record<RecipeLine>>> = HashMap::new();

        for line in lines {
            recipes.entry(line.product_variant_id).or_default().push(line);
        }

        Ok(variants
            .iter()
            .map(|variant| basis.variant_cost(variant, recipes.get(&variant.id).map_or(&[], Vec::as_slice)))
            .collect())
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
        models::{NewProductVariant, NewProductVersion, PrintedPieceId, Product},
        testing::product,
        types::{Positive, Sku},
    };

    const VERSION: ProductVersionId = ProductVersionId(1);
    const VARIANT: ProductVariantId = ProductVariantId(1);
    const PIECE_VERSION: PrintedPieceVersionId = PrintedPieceVersionId(1);
    const FILAMENT: FilamentId = FilamentId(1);
    const CABLE: MaterialId = MaterialId(1);
    const BOX: MaterialId = MaterialId(2);

    fn unit_price(lot_price: Decimal, quantity_per_lot: Decimal) -> UnitPrice {
        UnitPrice {
            lot_price: NonNegative::new(Price::new(lot_price)).unwrap(),
            quantity_per_lot: Positive::new(Scalar::new(quantity_per_lot)).unwrap(),
        }
    }

    /// A machine of the machine model `machine_model`, with a nozzle of `nozzle` µm, costing `hourly_cost` € an hour.
    fn machine(machine_model: i64, nozzle: u32, hourly_cost: Decimal) -> AvailableMachine {
        AvailableMachine {
            machine_model_id: MachineModelId(machine_model),
            nozzle_diameter: Length::from_micrometres(nozzle),
            hourly_cost: Exact::from(PricePerTime::new(hourly_cost)),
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
            quantity: Positive::new(Scalar::new(quantity)).unwrap(),
        }
    }

    fn cost(best_price: Decimal, best_quality: Decimal) -> Option<ManufacturingCost> {
        Some(ManufacturingCost {
            best_price: Price::new(best_price),
            best_quality: Price::new(best_quality),
        })
    }

    /// A filament at 20 € a spool, a cable at 12.90 € for 10 m and boxes at 3 € for 10, a loss rate of 5 %, 30 minutes
    /// of labour at 20 € an hour, a piece printing as 100 g in 2 h rated 3 stars on the model 1, and as 80 g in 3 h
    /// rated 5 stars on the model 2, and four machines.
    fn basis() -> CostBasis {
        CostBasis {
            loss_rate: NonNegative::new(Scalar::new(dec!(0.05))).unwrap(),
            machines: vec![
                machine(1, 400, dec!(1)),
                machine(2, 400, dec!(1)),
                machine(2, 400, dec!(1.2)),
                // Cheaper, but with a nozzle no profile is for.
                machine(1, 600, dec!(0.1)),
            ],
            profiles: HashMap::from([(PIECE_VERSION, vec![profile(1, 100, 2, 3), profile(2, 80, 3, 5)])]),
            filament_prices: HashMap::from([(FILAMENT, unit_price(dec!(20), dec!(1000)))]),
            material_prices: HashMap::from([
                (CABLE, unit_price(dec!(12.90), dec!(10))),
                (BOX, unit_price(dec!(3), dec!(10))),
            ]),
            labour_costs_by_version: HashMap::from([(VERSION, Exact::from(Price::new(10)))]),
        }
    }

    #[test]
    fn a_piece_costs_its_filament_with_its_loss_and_its_printing_time_on_each_machine_able_to_print_it() {
        let basis = basis();

        // On the model 1: 100 g × 0.02 €/g × 1.05 + 2 h × 1 €/h = 4.1 €. On the model 2: 80 g × 0.02 €/g × 1.05
        // + 3 h × 1 €/h = 4.68 €, or 5.28 € on the dearer machine.
        assert_eq!(
            basis.element_cost(&pieces(1)),
            Some(ManufacturingCost {
                best_price: Exact::from(Price::new(dec!(4.1))),
                best_quality: Exact::from(Price::new(dec!(4.68))),
            })
        );
        assert_eq!(
            basis.element_cost(&pieces(2)),
            Some(ManufacturingCost {
                best_price: Exact::from(Price::new(dec!(8.2))),
                best_quality: Exact::from(Price::new(dec!(9.36))),
            })
        );
    }

    #[test]
    fn a_variant_adds_its_lines_and_its_labour() {
        let lines = [
            line(1, pieces(2)),
            line(2, material(CABLE, dec!(1.5))),
            line(3, material(BOX, dec!(1))),
        ];

        assert_eq!(
            basis().variant_cost(&variant(), &lines),
            ProductVariantCost {
                product_variant_id: VARIANT,
                // 8.2 + 1.935 + 0.3 + 10 and 9.36 + 1.935 + 0.3 + 10.
                manufacturing_cost: cost(dec!(20.435), dec!(21.595)),
                labour_cost: Some(Price::new(10)),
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
        let mut basis = basis();

        basis.material_prices.insert(CABLE, unit_price(dec!(10), dec!(3)));
        basis
            .labour_costs_by_version
            .insert(VERSION, Exact::from(Price::new(0)));

        let lines = [line(1, material(CABLE, dec!(1))), line(2, material(CABLE, dec!(1)))];
        let variant_cost = basis.variant_cost(&variant(), &lines);

        assert_eq!(
            variant_cost.recipe_lines[0].cost.map(|cost| cost.best_price),
            Some(Price::new(dec!(3.3333333333)))
        );
        assert_eq!(
            variant_cost.manufacturing_cost.map(|cost| cost.best_price),
            Some(Price::new(dec!(6.6666666667)))
        );
    }

    #[test]
    fn a_variant_has_no_cost_until_each_line_and_its_labour_have_one() {
        let lines = [line(1, pieces(1)), line(2, material(CABLE, dec!(1.5)))];

        let mut unpriced = basis();
        unpriced.material_prices.clear();

        let mut unprintable = basis();
        unprintable
            .machines
            .retain(|machine| machine.nozzle_diameter != Length::from_micrometres(400));

        let mut unstaffed = basis();
        unstaffed.labour_costs_by_version.clear();

        for (basis, unknown_line) in [(unpriced, Some(1)), (unprintable, Some(0)), (unstaffed, None)] {
            let variant_cost = basis.variant_cost(&variant(), &lines);

            assert_eq!(variant_cost.manufacturing_cost, None);

            for (index, line) in variant_cost.recipe_lines.iter().enumerate() {
                assert_eq!(line.cost.is_none(), Some(index) == unknown_line, "{basis:?}");
            }
        }
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn finds_the_costs_of_every_variant_of_a_version_or_of_a_variant(pool: PgPool) {
        let mut database = Database::from(pool);
        let lamp = database.repository::<Product>().insert(&product("Lamp")).await.unwrap();
        let mut variant_ids = Vec::new();

        for _ in 0..2 {
            let version = database
                .repository::<ProductVersion>()
                .insert(&(
                    lamp.id,
                    NewProductVersion {
                        price: Some(NonNegative::new(Price::new(50)).unwrap()),
                        ..NewProductVersion::default()
                    },
                ))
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
                    },
                ))
                .await
                .unwrap();

            variant_ids.push((version.id, variant.id));
        }

        let [(_, first), (second_version, second)] = variant_ids[..] else {
            unreachable!()
        };
        let uncosted = |product_variant_id| ProductVariantCost {
            product_variant_id,
            manufacturing_cost: None,
            labour_cost: None,
            recipe_lines: Vec::new(),
        };

        assert_eq!(
            database.view::<ProductVariantCost>().fetch_all().await.unwrap(),
            [uncosted(first), uncosted(second)]
        );
        assert_eq!(
            database
                .view::<ProductVariantCost>()
                .find(ProductVariantCostFilter::from_product_version(second_version))
                .await
                .unwrap(),
            [uncosted(second)]
        );
        assert_eq!(
            database
                .view::<ProductVariantCost>()
                .find(ProductVariantCostFilter::from_product_variant(first))
                .await
                .unwrap(),
            [uncosted(first)]
        );

        let mut transaction = database.begin().await.unwrap();

        assert!(matches!(
            transaction.view::<ProductVariantCost>().fetch_all().await,
            Err(Error::IsolationLevel { .. })
        ));
    }
}
