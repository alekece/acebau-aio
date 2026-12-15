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
    Connection, Error, Expanded, Handle, Record,
    handle::AsRepository,
    models::{
        Environment, Filament, FilamentId, Machine, MachineFilter, MachineModelId, MachineState, Material, MaterialId,
        PrintProfile, PrintProfileFilter, PrintedPieceVersionId, ProductId, ProductVariant, ProductVariantId,
        ProductVersion, ProductVersionId, RecipeElement, RecipeLine, RecipeLineFilter, RecipeLineId, Settings,
        ShownCost, UnitPrice,
    },
    types::{NonNegative, Rating},
};

/// What making something costs, excluding VAT, with each printed piece at best price and at best quality.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct ManufacturingCost {
    /// Each printed piece on the profile and machine that print it for least.
    pub best_price: Price,
    /// Each printed piece on its best rated profiles, on the one and the machine that print it for least.
    pub best_quality: Price,
    /// The one of the two the settings show.
    pub shown: Price,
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
pub struct VariantCost {
    /// Its recipe lines and its labour; none until each of them has a cost, or when too large to be calculated.
    #[cfg_attr(feature = "utoipa", schema(required = true))]
    pub manufacturing_cost: Option<ManufacturingCost>,
    /// Its version's labour time at the labour rate of the version's environment; none until the version has both.
    #[cfg_attr(feature = "utoipa", schema(required = true))]
    pub labour_cost: Option<Price>,
    /// What each line of its recipe costs, in the recipe's order.
    pub recipe_lines: Vec<RecipeLineCost>,
}

/// A variant's manufacturing cost, the one the settings show, split by what it pays for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct CostSplit {
    /// The whole cost, the sum of the four parts.
    pub total: Price,
    /// Its printed pieces, their filament and machine time included.
    pub printing: Price,
    /// Its materials other than packaging.
    pub materials: Price,
    /// Its materials of the packaging kind.
    pub packaging: Price,
    pub labour: Price,
}

/// A [`CostSplit`] in the middle of a calculation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct ExactCostSplit {
    printing: Exact<Price>,
    materials: Exact<Price>,
    packaging: Exact<Price>,
    labour: Exact<Price>,
}

/// A cost in the middle of a calculation, at best price and at best quality.
#[derive(Debug, Clone, PartialEq, Eq)]
struct ExactCost {
    best_price: Exact<Price>,
    best_quality: Exact<Price>,
}

/// An available machine, as a profile picks it: its machine model, its nozzle diameter and its exact hourly cost.
#[derive(Debug)]
struct AvailableMachine {
    machine_model_id: MachineModelId,
    nozzle_diameter: Length,
    hourly_cost: Exact<PricePerTime>,
}

/// What the costs of a variant's recipe lines and labour are calculated from.
#[derive(Debug)]
pub(super) struct CostBasis {
    /// The share a filament's mass is increased by for the filament lost while printing.
    loss_rate: NonNegative<Scalar>,
    machines: Vec<AvailableMachine>,
    /// The print profiles of each printed piece version the recipe uses.
    profiles: HashMap<PrintedPieceVersionId, Vec<PrintProfile>>,
    /// The best offer of each filament the recipe uses that has offers.
    filament_prices: HashMap<FilamentId, UnitPrice>,
    /// The best offer of each material the recipe uses that has offers.
    material_prices: HashMap<MaterialId, UnitPrice>,
    /// The version's labour time at its environment's labour rate, when it has both.
    labour_cost: Option<Exact<Price>>,
}

impl ExactCost {
    /// `cost` both at best price and at best quality, for what does not depend on a profile.
    fn same(cost: Exact<Price>) -> Self {
        Self {
            best_price: cost.clone(),
            best_quality: cost,
        }
    }

    /// The one of the two `shown` picks.
    fn shown(self, shown: ShownCost) -> Exact<Price> {
        match shown {
            ShownCost::BestPrice => self.best_price,
            ShownCost::BestQuality => self.best_quality,
        }
    }

    /// The cost carried to ten decimal places when a decimal cannot hold it, with the one `shown` picks. Fails only
    /// when it is too large for a decimal.
    fn carried(self, shown: ShownCost) -> Result<ManufacturingCost, InexactError> {
        Ok(ManufacturingCost {
            best_price: self.best_price.clone().carried()?,
            best_quality: self.best_quality.clone().carried()?,
            shown: self.shown(shown).carried()?,
        })
    }
}

impl ExactCostSplit {
    /// The whole cost.
    pub(super) fn total(&self) -> Exact<Price> {
        self.printing.clone() + self.materials.clone() + self.packaging.clone() + self.labour.clone()
    }

    /// The split carried to ten decimal places when a decimal cannot hold a part or the total. Fails only when one is
    /// too large for a decimal.
    pub(super) fn carried(self) -> Result<CostSplit, InexactError> {
        Ok(CostSplit {
            total: self.total().carried()?,
            printing: self.printing.carried()?,
            materials: self.materials.carried()?,
            packaging: self.packaging.carried()?,
            labour: self.labour.carried()?,
        })
    }
}

impl Add for ExactCost {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        Self {
            best_price: self.best_price + other.best_price,
            best_quality: self.best_quality + other.best_quality,
        }
    }
}

impl CostBasis {
    /// What `lines`, of variants of `version`, are costed from with `settings`: the available machines, the profiles
    /// of their printed pieces, the best offers of their filaments and materials, and the version's labour cost.
    pub(super) async fn load<C: Connection>(
        connection: &mut C,
        version: &ProductVersion,
        settings: &Settings,
        lines: &[Record<RecipeLine>],
    ) -> Result<Self, Error> {
        let mut profiles = HashMap::new();
        let mut filament_ids = Vec::new();
        let mut material_ids = Vec::new();

        for line in lines {
            match line.element {
                RecipeElement::PrintedPiece {
                    printed_piece_version_id,
                    filament_id,
                    ..
                } => {
                    filament_ids.push(filament_id);

                    if let Entry::Vacant(entry) = profiles.entry(printed_piece_version_id) {
                        let version_profiles = connection
                            .repository::<PrintProfile>()
                            .find(PrintProfileFilter::from_printed_piece_version(printed_piece_version_id))
                            .await?;

                        entry.insert(version_profiles.into_iter().map(|profile| profile.data).collect());
                    }
                }
                RecipeElement::Material { material_id, .. } => material_ids.push(material_id),
            }
        }

        let filament_prices = connection
            .repository::<Expanded<Filament>>()
            .fetch_many(&filament_ids)
            .await?
            .into_iter()
            .filter_map(|filament| Some((filament.id, filament.metadata.best_price()?)))
            .collect();

        let material_prices = connection
            .repository::<Expanded<Material>>()
            .fetch_many(&material_ids)
            .await?
            .into_iter()
            .filter_map(|material| Some((material.id, material.metadata.best_price()?)))
            .collect();

        let machines = connection
            .repository::<Expanded<Machine>>()
            .find(MachineFilter::default())
            .await?
            .into_iter()
            .filter(|machine| machine.entity.state == MachineState::Available)
            .filter_map(|machine| {
                Some(AvailableMachine {
                    machine_model_id: machine.entity.machine_model_id,
                    nozzle_diameter: *machine.entity.nozzle_diameter,
                    hourly_cost: machine.exact_hourly_cost(settings.overhead_rate).ok()?,
                })
            })
            .collect();

        let labour_cost = match (version.labour_time, version.environment_id) {
            (Some(labour_time), Some(environment_id)) => {
                let environment = connection
                    .repository::<Environment>()
                    .fetch_by_id(environment_id)
                    .await?;

                Some(Exact::from(*environment.labour_rate).over(Exact::from(*labour_time)))
            }
            _ => None,
        };

        Ok(Self {
            loss_rate: settings.loss_rate,
            machines,
            profiles,
            filament_prices,
            material_prices,
            labour_cost,
        })
    }

    /// What `element` costs; none while its material or filament has no offer, or no available machine has a profile
    /// for its piece.
    fn element_cost(&self, element: &RecipeElement) -> Option<ExactCost> {
        match *element {
            RecipeElement::Material { material_id, quantity } => {
                let price = self.material_prices.get(&material_id)?;

                Exact::from(*price.lot_price)
                    .scaled(quantity.value())
                    .checked_divided_by(price.quantity_per_lot.value())
                    .ok()
                    .map(ExactCost::same)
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

                Some(ExactCost {
                    best_price: best_price.clone().scaled(count),
                    best_quality: best_quality.clone().scaled(count),
                })
            }
        }
    }

    /// The cost `shown` of a variant made of `lines`, split between its printed pieces, its other materials, its
    /// packaging and its labour; none until each line and the labour have a cost.
    pub(super) fn cost_split(&self, lines: &[Record<RecipeLine>], shown: ShownCost) -> Option<ExactCostSplit> {
        let zero = || Exact::from(Price::default());

        let mut split = ExactCostSplit {
            printing: zero(),
            materials: zero(),
            packaging: zero(),
            labour: self.labour_cost.clone()?,
        };

        for line in lines {
            let cost = self.element_cost(&line.element)?.shown(shown);

            let part = match line.element {
                RecipeElement::PrintedPiece { .. } => &mut split.printing,
                RecipeElement::Material { .. } if line.packaging => &mut split.packaging,
                RecipeElement::Material { .. } => &mut split.materials,
            };

            *part = part.clone() + cost;
        }

        Some(split)
    }

    /// What a variant made of `lines` costs, its labour included, each cost picking the one `shown` says.
    fn variant_cost(&self, lines: &[Record<RecipeLine>], shown: ShownCost) -> VariantCost {
        let line_costs: Vec<(RecipeLineId, Option<ExactCost>)> = lines
            .iter()
            .map(|line| (line.id, self.element_cost(&line.element)))
            .collect();

        let manufacturing_cost = line_costs
            .iter()
            .map(|(_, cost)| cost.clone())
            .chain([self.labour_cost.clone().map(ExactCost::same)])
            .collect::<Option<Vec<_>>>()
            .and_then(|costs| costs.into_iter().reduce(Add::add))
            .and_then(|cost| cost.carried(shown).ok());

        VariantCost {
            manufacturing_cost,
            labour_cost: self.labour_cost.clone().and_then(|cost| cost.carried().ok()),
            recipe_lines: line_costs
                .into_iter()
                .map(|(recipe_line_id, cost)| RecipeLineCost {
                    recipe_line_id,
                    cost: cost.and_then(|cost| cost.carried(shown).ok()),
                })
                .collect(),
        }
    }
}

impl<C: Connection> Handle<'_, C, ProductVariant, AsRepository> {
    /// What the variant `id` of the version `product_version_id` of the product `product_id` costs to make: each line
    /// of its recipe and its labour, and their sum once each has a cost. A printed piece is costed on each available
    /// machine with a profile for its model and nozzle diameter, its filament's mass increased by the settings' loss
    /// rate; a material or a filament at its best offer. Read it in one repeatable-read transaction so its figures
    /// agree. Fails with [`Error::NotFound`] when the product has no such version or the version no such variant.
    pub async fn manufacturing_cost(
        mut self,
        product_id: ProductId,
        product_version_id: ProductVersionId,
        id: ProductVariantId,
    ) -> Result<VariantCost, Error> {
        self.repository::<ProductVariant>()
            .fetch_of(product_id, product_version_id, id)
            .await?;

        let version = self
            .repository::<ProductVersion>()
            .fetch_by_id(product_version_id)
            .await?;
        let settings = self.singleton::<Settings>().fetch().await?;
        let lines = self
            .repository::<RecipeLine>()
            .find(RecipeLineFilter::from_product_variant(id))
            .await?;
        let basis = CostBasis::load(&mut **self, &version, &settings, &lines).await?;

        Ok(basis.variant_cost(&lines, settings.shown_cost))
    }
}

#[cfg(test)]
mod tests {
    use acebau_unit::Time;
    use rust_decimal::dec;

    use super::*;
    use crate::{
        models::{PrintedPieceId, ProductVariantId},
        types::Positive,
    };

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

    fn line(id: i64, element: RecipeElement) -> Record<RecipeLine> {
        Record {
            id: RecipeLineId(id),
            data: RecipeLine {
                product_variant_id: ProductVariantId(1),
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

    fn cost(best_price: Decimal, best_quality: Decimal, shown: Decimal) -> Option<ManufacturingCost> {
        Some(ManufacturingCost {
            best_price: Price::new(best_price),
            best_quality: Price::new(best_quality),
            shown: Price::new(shown),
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
            labour_cost: Some(Exact::from(Price::new(10))),
        }
    }

    #[test]
    fn a_piece_costs_its_filament_with_its_loss_and_its_printing_time_on_each_machine_able_to_print_it() {
        let basis = basis();

        // On the model 1: 100 g × 0.02 €/g × 1.05 + 2 h × 1 €/h = 4.1 €. On the model 2: 80 g × 0.02 €/g × 1.05
        // + 3 h × 1 €/h = 4.68 €, or 5.28 € on the dearer machine.
        assert_eq!(
            basis.element_cost(&pieces(1)),
            Some(ExactCost {
                best_price: Exact::from(Price::new(dec!(4.1))),
                best_quality: Exact::from(Price::new(dec!(4.68))),
            })
        );
        assert_eq!(
            basis.element_cost(&pieces(2)),
            Some(ExactCost {
                best_price: Exact::from(Price::new(dec!(8.2))),
                best_quality: Exact::from(Price::new(dec!(9.36))),
            })
        );
    }

    #[test]
    fn a_variant_adds_its_lines_and_its_labour_and_shows_the_cost_the_settings_pick() {
        let lines = [
            line(1, pieces(2)),
            line(2, material(CABLE, dec!(1.5))),
            line(3, material(BOX, dec!(1))),
        ];

        assert_eq!(
            basis().variant_cost(&lines, ShownCost::BestQuality),
            VariantCost {
                // 8.2 + 1.935 + 0.3 + 10 and 9.36 + 1.935 + 0.3 + 10.
                manufacturing_cost: cost(dec!(20.435), dec!(21.595), dec!(21.595)),
                labour_cost: Some(Price::new(10)),
                recipe_lines: vec![
                    RecipeLineCost {
                        recipe_line_id: RecipeLineId(1),
                        cost: cost(dec!(8.2), dec!(9.36), dec!(9.36)),
                    },
                    RecipeLineCost {
                        recipe_line_id: RecipeLineId(2),
                        cost: cost(dec!(1.935), dec!(1.935), dec!(1.935)),
                    },
                    RecipeLineCost {
                        recipe_line_id: RecipeLineId(3),
                        cost: cost(dec!(0.3), dec!(0.3), dec!(0.3)),
                    },
                ],
            }
        );
        assert_eq!(
            basis()
                .variant_cost(&lines, ShownCost::BestPrice)
                .manufacturing_cost
                .map(|cost| cost.shown),
            Some(Price::new(dec!(20.435)))
        );
    }

    #[test]
    fn costs_are_carried_only_once_added_up() {
        let mut basis = basis();

        basis.material_prices.insert(CABLE, unit_price(dec!(10), dec!(3)));
        basis.labour_cost = Some(Exact::from(Price::new(0)));

        let lines = [line(1, material(CABLE, dec!(1))), line(2, material(CABLE, dec!(1)))];
        let variant_cost = basis.variant_cost(&lines, ShownCost::BestPrice);

        assert_eq!(
            variant_cost.recipe_lines[0].cost.map(|cost| cost.shown),
            Some(Price::new(dec!(3.3333333333)))
        );
        assert_eq!(
            variant_cost.manufacturing_cost.map(|cost| cost.shown),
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
        unstaffed.labour_cost = None;

        for (basis, unknown_line) in [(unpriced, Some(1)), (unprintable, Some(0)), (unstaffed, None)] {
            let variant_cost = basis.variant_cost(&lines, ShownCost::BestQuality);

            assert_eq!(variant_cost.manufacturing_cost, None);
            assert_eq!(basis.cost_split(&lines, ShownCost::BestQuality), None);

            for (index, line) in variant_cost.recipe_lines.iter().enumerate() {
                assert_eq!(line.cost.is_none(), Some(index) == unknown_line, "{basis:?}");
            }
        }
    }

    #[test]
    fn a_split_gives_each_line_to_its_part_at_the_cost_shown_and_adds_up_to_it() {
        let mut packaging = line(3, material(BOX, dec!(1)));
        packaging.data.packaging = true;

        let lines = [line(1, pieces(2)), line(2, material(CABLE, dec!(1.5))), packaging];
        let basis = basis();
        let split = |shown| basis.cost_split(&lines, shown).unwrap().carried().unwrap();

        assert_eq!(
            split(ShownCost::BestQuality),
            CostSplit {
                total: Price::new(dec!(21.595)),
                printing: Price::new(dec!(9.36)),
                materials: Price::new(dec!(1.935)),
                packaging: Price::new(dec!(0.3)),
                labour: Price::new(10),
            }
        );
        assert_eq!(
            (split(ShownCost::BestPrice).printing, split(ShownCost::BestPrice).total),
            (Price::new(dec!(8.2)), Price::new(dec!(20.435)))
        );

        for shown in [ShownCost::BestPrice, ShownCost::BestQuality] {
            assert_eq!(
                Some(split(shown).total),
                basis
                    .variant_cost(&lines, shown)
                    .manufacturing_cost
                    .map(|cost| cost.shown)
            );
        }
    }
}
