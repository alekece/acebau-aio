//! Machines, their PostgreSQL storage and what an hour of printing on each costs.

mod repository;
mod settings;

use std::num::NonZeroU32;

use acebau_unit::{
    Decimal, Exact, Fraction, InexactError, Length, PeriodUnit, Price, PricePerTime, Time, TimePerPeriod, TimeUnit,
};
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, Row, postgres::PgRow};
use struct_patch::Patch;
use time::Date;

pub use self::{
    repository::MachineRepository,
    settings::{LifetimeWarning, MachineSettings, OverheadFactor, SettingError},
};
use crate::{
    Entity, Record,
    models::{Environment, EnvironmentId, MachineModel, MachineModelId},
    types::{NonBlank, NonNegative, Positive},
};

/// The hours in a year of 365 days.
const HOURS_PER_YEAR: u32 = 8760;

#[cfg(feature = "utoipa")]
type MachineRecord = Record<Machine>;

/// The identifier of a machine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, sqlx::Type)]
#[sqlx(transparent)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(transparent))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct MachineId(pub i64);

/// Whether a machine can print: only an available one is used for production, but every machine shares its
/// environment's fixed costs. A new machine is available.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, sqlx::Type)]
#[sqlx(type_name = "machine_state", rename_all = "lowercase")]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "lowercase"))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema), schema(rename_all = "lowercase"))]
pub enum MachineState {
    #[default]
    Available,
    Maintenance,
    Broken,
}

/// Which machines to find: every one, or only those of a machine model, in an environment, or both.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Deserialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::IntoParams), into_params(parameter_in = Query))]
pub struct MachineFilter {
    /// Only the machines of the machine model with this identifier.
    #[cfg_attr(feature = "utoipa", param(value_type = Option<i64>))]
    pub machine_model: Option<MachineModelId>,
    /// Only the machines in the environment with this identifier.
    #[cfg_attr(feature = "utoipa", param(value_type = Option<i64>))]
    pub environment: Option<EnvironmentId>,
}

/// A machine with its figures, calculated each time it is read, never entered.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct MachineReport {
    #[cfg_attr(feature = "serde", serde(flatten))]
    #[cfg_attr(feature = "utoipa", schema(value_type = MachineRecord))]
    pub record: Record<Machine>,
    /// What an hour of printing on it costs, excluding VAT; null when too large to be calculated.
    #[cfg_attr(feature = "utoipa", schema(required = true))]
    pub hourly_cost: Option<PricePerTime>,
    /// The share of its machine model's average lifetime it has printed, above 1 past it; null when too large to be
    /// calculated.
    #[cfg_attr(feature = "utoipa", schema(required = true))]
    pub lifetime_used: Option<Fraction>,
    pub lifetime: LifetimeStatus,
}

/// How much of its average lifetime a machine has printed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "snake_case"))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema), schema(rename_all = "snake_case"))]
pub enum LifetimeStatus {
    /// Below the warning share of its average lifetime.
    Sound,
    /// From the warning share of its average lifetime, below the whole of it.
    Ageing,
    /// At or past its whole average lifetime.
    WornOut,
}

/// A machine with its machine model, its environment and how many machines run in that environment, itself included:
/// all its figures need.
struct ExpandedMachine {
    record: Record<Machine>,
    machine_model: MachineModel,
    environment: Environment,
    machines_in_environment: NonZeroU32,
}

impl ExpandedMachine {
    /// The machine with its figures calculated with `settings`.
    fn report(self, settings: &MachineSettings) -> MachineReport {
        MachineReport {
            hourly_cost: self.hourly_cost(settings.overhead_factor).ok(),
            lifetime_used: self.lifetime_used().ok(),
            lifetime: self.lifetime_status(settings.lifetime_warning),
            record: self.record,
        }
    }

    /// What an hour of printing on it costs: its electricity and amortization, multiplied by `overhead_factor`, plus
    /// its share of its environment's fixed costs over the expected printing hours of the machines running there,
    /// itself included.
    ///
    /// Its electricity is its machine model's power consumption at the environment's electricity price. Its
    /// amortization is its purchase price and additional parts over its machine model's average lifetime, plus the
    /// machine model's maintenance cost over its expected printing hours. A machine is expected to print the hours of
    /// a year of 365 days times its environment's usage. A value left undefined counts as 0. The result is exact,
    /// carried to ten decimal places when a decimal cannot hold it; it fails when it is too large for a decimal or a
    /// divisor is 0.
    fn hourly_cost(&self, overhead_factor: OverheadFactor) -> Result<PricePerTime, InexactError> {
        let Self {
            record,
            machine_model,
            environment,
            machines_in_environment,
        } = self;

        let hour = Exact::from(Time::from_hours(1));

        let expected_hours = Exact::from(TimePerPeriod::with_units(
            HOURS_PER_YEAR,
            TimeUnit::Hour,
            PeriodUnit::Year,
        ))
        .scaled(environment.usage.get().value());

        let electricity = Exact::from(environment.electricity_price.get())
            .over(Exact::from(machine_model.power_consumption.get()).during(hour.clone()))
            .checked_per(hour)?;

        let additional_parts = record
            .data
            .additional_parts
            .map(|parts| parts.get())
            .unwrap_or_default();
        let maintenance_cost = machine_model
            .maintenance_cost
            .map(|cost| cost.get())
            .unwrap_or_default();
        let fixed_costs = environment.fixed_costs.map(|costs| costs.get()).unwrap_or_default();
        let purchase = Exact::from(record.data.purchase_price.get()) + Exact::from(additional_parts);

        let amortization = purchase.checked_per(Exact::from(machine_model.average_lifetime.get()))?
            + Exact::from(maintenance_cost).checked_per(expected_hours.clone())?;

        let shared_hours = expected_hours.scaled(Decimal::from(machines_in_environment.get()));
        let fixed_share = Exact::from(fixed_costs).checked_per(shared_hours)?;

        ((electricity + amortization).scaled(overhead_factor.get()) + fixed_share).carried()
    }

    /// The share of its machine model's average lifetime it has printed, above 1 past it. Carried to ten decimal
    /// places when a decimal cannot hold it; fails when it is too large for a decimal.
    fn lifetime_used(&self) -> Result<Fraction, InexactError> {
        Exact::from(self.record.data.printed_time.get())
            .checked_fraction_of(Exact::from(self.machine_model.average_lifetime.get()))?
            .carried()
    }

    /// How much of its machine model's average lifetime it has printed: ageing from the `warning` share, worn out from
    /// the whole of it.
    fn lifetime_status(&self, warning: LifetimeWarning) -> LifetimeStatus {
        let printed = Exact::from(self.record.data.printed_time.get());
        let lifetime = Exact::from(self.machine_model.average_lifetime.get());

        if printed >= lifetime {
            LifetimeStatus::WornOut
        } else if printed >= lifetime.scaled(warning.get().value()) {
            LifetimeStatus::Ageing
        } else {
            LifetimeStatus::Sound
        }
    }
}

impl FromRow<'_, PgRow> for ExpandedMachine {
    fn from_row(row: &PgRow) -> Result<Self, sqlx::Error> {
        let machines_in_environment: i64 = row.try_get("machines_in_environment")?;

        let machines_in_environment = u32::try_from(machines_in_environment)
            .ok()
            .and_then(NonZeroU32::new)
            .ok_or_else(|| sqlx::Error::Decode("the machine count is outside 1 to 2³² - 1".into()))?;

        Ok(Self {
            record: Record::from_row(row)?,
            machine_model: MachineModel {
                brand: row.try_get("brand")?,
                name: row.try_get("machine_model_name")?,
                power_consumption: row.try_get("power_consumption")?,
                average_lifetime: row.try_get("average_lifetime")?,
                maintenance_cost: row.try_get("maintenance_cost")?,
            },
            environment: Environment {
                name: row.try_get("environment_name")?,
                electricity_price: row.try_get("electricity_price")?,
                usage: row.try_get("usage")?,
                fixed_costs: row.try_get("fixed_costs")?,
                labour_rate: row.try_get("labour_rate")?,
            },
            machines_in_environment,
        })
    }
}

/// A physical printer of a machine model, running in an environment. Prices exclude VAT.
#[derive(Debug, Clone, PartialEq, Eq, Patch, sqlx::FromRow)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
#[patch(attribute(cfg_attr(
    feature = "serde",
    serde_with::apply(
        Option<Option<_>> => #[serde(default, with = "::serde_with::rust::double_option")],
        Option<NonBlank> => #[serde(default, deserialize_with = "crate::types::deserialize_present")],
        Option<MachineModelId> => #[serde(default, deserialize_with = "crate::types::deserialize_present")],
        Option<EnvironmentId> => #[serde(default, deserialize_with = "crate::types::deserialize_present")],
        Option<NonNegative<_>> => #[serde(default, deserialize_with = "crate::types::deserialize_present")],
        Option<Positive<_>> => #[serde(default, deserialize_with = "crate::types::deserialize_present")],
        Option<MachineState> => #[serde(default, deserialize_with = "crate::types::deserialize_present")],
    )
)))]
#[patch(attribute(cfg_attr(
    feature = "utoipa",
    serde_with::apply(
        Option<Option<_>> => #[schema(nullable = true)],
        Option<NonBlank> => #[schema(nullable = false)],
        Option<MachineModelId> => #[schema(nullable = false)],
        Option<EnvironmentId> => #[schema(nullable = false)],
        Option<NonNegative<_>> => #[schema(nullable = false)],
        Option<Positive<_>> => #[schema(nullable = false)],
        Option<MachineState> => #[schema(nullable = false)],
    )
)))]
#[patch(attribute(derive(Debug, Default, PartialEq)))]
#[patch(attribute(cfg_attr(feature = "serde", derive(Deserialize))))]
#[patch(attribute(cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))))]
pub struct Machine {
    /// Unique among machines.
    pub nickname: NonBlank,
    /// The machine model it is.
    pub machine_model_id: MachineModelId,
    /// The environment it runs in.
    pub environment_id: EnvironmentId,
    /// What it was bought for, at least 0.
    pub purchase_price: NonNegative<Price>,
    /// What the parts it needed to start, such as a build plate, cost, at least 0.
    #[cfg_attr(feature = "serde", serde(default))]
    pub additional_parts: Option<NonNegative<Price>>,
    /// The diameter of its nozzle, above 0.
    pub nozzle_diameter: Positive<Length>,
    /// When it was bought.
    #[cfg_attr(feature = "serde", serde(default))]
    pub purchase_date: Option<Date>,
    /// The time it has printed, read from the printer, at least 0.
    pub printed_time: NonNegative<Time>,
    /// Whether it can print; available when left out.
    #[cfg_attr(feature = "serde", serde(default))]
    #[cfg_attr(feature = "utoipa", schema(default = "available"))]
    pub state: MachineState,
}

impl Entity for Machine {
    type Id = MachineId;
    type Patch = MachinePatch;
}

#[cfg(test)]
mod tests {
    use acebau_unit::{Power, PricePerEnergy, PricePerPeriod, PriceUnit};
    use rust_decimal::dec;

    use super::*;
    use crate::types::Percentage;

    /// A machine bought `price` € with `parts` € of parts, having printed `printed` hours.
    fn machine(price: u32, parts: u32, printed: u32) -> Machine {
        Machine {
            nickname: NonBlank::new("Bambi").unwrap(),
            machine_model_id: MachineModelId(1),
            environment_id: EnvironmentId(1),
            purchase_price: NonNegative::new(Price::new(price)).unwrap(),
            additional_parts: Some(NonNegative::new(Price::new(parts)).unwrap()),
            nozzle_diameter: Positive::new(Length::from_micrometres(400)).unwrap(),
            purchase_date: None,
            printed_time: NonNegative::new(Time::from_hours(printed)).unwrap(),
            state: MachineState::default(),
        }
    }

    /// A machine model of `power` W lasting `lifetime` printing hours, maintained for `maintenance` € a year.
    fn machine_model(power: u32, lifetime: u32, maintenance: u32) -> MachineModel {
        MachineModel {
            brand: NonBlank::new("Bambu Lab").unwrap(),
            name: NonBlank::new("P1S").unwrap(),
            power_consumption: Positive::new(Power::from_watts(power)).unwrap(),
            average_lifetime: Positive::new(Time::from_hours(lifetime)).unwrap(),
            maintenance_cost: Some(NonNegative::new(PricePerPeriod::new(maintenance)).unwrap()),
        }
    }

    /// An environment with electricity at `electricity` €/kWh, `usage` and `fixed` € of costs a month.
    fn environment(electricity: Decimal, usage: Decimal, fixed: u32) -> Environment {
        Environment {
            name: NonBlank::new("Local Lorient").unwrap(),
            electricity_price: NonNegative::new(PricePerEnergy::new(electricity)).unwrap(),
            usage: Percentage::new(Fraction::new(usage)).unwrap(),
            fixed_costs: Some(
                NonNegative::new(PricePerPeriod::with_units(fixed, PriceUnit::Euro, PeriodUnit::Month)).unwrap(),
            ),
            labour_rate: NonNegative::new(PricePerTime::new(20)).unwrap(),
        }
    }

    /// `machine` of `machine_model` in `environment`, among `count` machines running there.
    fn expanded(
        machine: Machine,
        machine_model: MachineModel,
        environment: Environment,
        count: u32,
    ) -> ExpandedMachine {
        ExpandedMachine {
            record: Record {
                id: MachineId(1),
                data: machine,
            },
            machine_model,
            environment,
            machines_in_environment: NonZeroU32::new(count).unwrap(),
        }
    }

    #[test]
    fn hourly_cost_adds_the_machine_and_its_share_of_the_fixed_costs() {
        let bambi = machine(549, 45, 0);
        let p1s = machine_model(110, 21_900, 55);
        let lorient = environment(dec!(0.21), dec!(0.35), 450);
        let overhead = OverheadFactor::default();

        let shared = expanded(bambi.clone(), p1s.clone(), lorient.clone(), 2)
            .hourly_cost(overhead)
            .unwrap();
        let alone = expanded(bambi.clone(), p1s.clone(), lorient, 1)
            .hourly_cost(overhead)
            .unwrap();

        let machine_only = expanded(bambi, p1s, environment(dec!(0.21), dec!(0.35), 0), 2)
            .hourly_cost(overhead)
            .unwrap();

        // (0.11 kW × 0.21 + 594 / 21900 + 55 / 3066) × 1.3 + 5400 / (2 × 3066), exactly, then carried.
        assert_eq!(shared, PricePerTime::new(dec!(0.9692367841)));
        assert_eq!(alone, PricePerTime::new(dec!(1.8498630072)));
        assert_eq!(machine_only, PricePerTime::new(dec!(0.0886105610)));
        assert_eq!(shared.value().round_dp(2), dec!(0.97));
        assert_eq!(alone.value().round_dp(2), dec!(1.85));
    }

    #[test]
    fn hourly_cost_applies_the_overhead_to_the_machine_but_not_the_fixed_costs() {
        let model = machine_model(100, 8760, 0);
        let overhead = OverheadFactor::new(dec!(2)).unwrap();

        // 0.1 kW × 0.2 + 8760 / 8760 + 0, doubled.
        assert_eq!(
            expanded(
                machine(8760, 0, 0),
                model.clone(),
                environment(dec!(0.2), dec!(1), 0),
                1
            )
            .hourly_cost(overhead),
            Ok(PricePerTime::new(dec!(2.04)))
        );
        // 8760 € a year over 8760 hours, not doubled.
        assert_eq!(
            expanded(machine(0, 0, 0), model, environment(dec!(0), dec!(1), 730), 1).hourly_cost(overhead),
            Ok(PricePerTime::new(1))
        );
    }

    #[test]
    fn hourly_cost_counts_undefined_values_as_0() {
        let mut bambi = machine(8760, 0, 0);
        let mut model = machine_model(100, 8760, 0);
        let mut place = environment(dec!(0.2), dec!(1), 0);
        let overhead = OverheadFactor::new(dec!(2)).unwrap();

        bambi.additional_parts = None;
        model.maintenance_cost = None;
        place.fixed_costs = None;

        assert_eq!(
            expanded(bambi, model, place, 1).hourly_cost(overhead),
            Ok(PricePerTime::new(dec!(2.04)))
        );
    }

    #[test]
    fn hourly_cost_fails_when_too_large_for_a_decimal() {
        let mut costly = machine(0, 0, 0);
        let model = machine_model(110, 1, 0);

        costly.purchase_price = NonNegative::new(Price::new(Decimal::MAX)).unwrap();

        let costly = expanded(costly, model, environment(dec!(0.21), dec!(0.35), 450), 1);

        assert_eq!(costly.hourly_cost(OverheadFactor::default()), Err(InexactError));
        assert_eq!(costly.lifetime_used(), Ok(Fraction::default()));
    }

    #[test]
    fn lifetime_used_is_the_printed_hours_over_the_lifetime_and_can_pass_1() {
        let warning = LifetimeWarning::default();
        let printed = |hours, lifetime| {
            expanded(
                machine(0, 0, hours),
                machine_model(110, lifetime, 0),
                environment(dec!(0.21), dec!(0.35), 450),
                1,
            )
        };

        assert_eq!(printed(5_000, 20_000).lifetime_used(), Ok(Fraction::new(dec!(0.25))));
        assert_eq!(printed(30_000, 20_000).lifetime_used(), Ok(Fraction::new(dec!(1.5))));
        assert_eq!(printed(1, 3).lifetime_used(), Ok(Fraction::new(dec!(0.3333333333))));
        assert_eq!(printed(15_999, 20_000).lifetime_status(warning), LifetimeStatus::Sound);
        assert_eq!(printed(16_000, 20_000).lifetime_status(warning), LifetimeStatus::Ageing);
        assert_eq!(printed(19_999, 20_000).lifetime_status(warning), LifetimeStatus::Ageing);
        assert_eq!(
            printed(20_000, 20_000).lifetime_status(warning),
            LifetimeStatus::WornOut
        );
    }

    #[cfg(feature = "serde")]
    #[test]
    fn machines_deserialize_only_when_valid_with_optional_fields_left_out_defaulting() {
        let machine: Machine = serde_json::from_str(
            r#"{"nickname": " Bambi ", "machine_model_id": 1, "environment_id": 2, "purchase_price": "549",
                "nozzle_diameter": "400", "purchase_date": "2025-03-14", "printed_time": "8000"}"#,
        )
        .unwrap();

        assert_eq!(machine.nickname.as_str(), "Bambi");
        assert_eq!(machine.environment_id, EnvironmentId(2));
        assert_eq!(machine.additional_parts, None);
        assert_eq!(machine.state, MachineState::Available);
        assert_eq!(
            machine.purchase_date,
            Some(Date::from_calendar_date(2025, time::Month::March, 14).unwrap())
        );

        for invalid in [
            r#"{"nickname": " ", "machine_model_id": 1, "environment_id": 1, "purchase_price": "0", "nozzle_diameter": "400", "printed_time": "0"}"#,
            r#"{"nickname": "a", "machine_model_id": 1, "environment_id": 1, "purchase_price": "-1", "nozzle_diameter": "400", "printed_time": "0"}"#,
            r#"{"nickname": "a", "machine_model_id": 1, "environment_id": 1, "purchase_price": "0", "additional_parts": "-1", "nozzle_diameter": "400", "printed_time": "0"}"#,
            r#"{"nickname": "a", "machine_model_id": 1, "environment_id": 1, "purchase_price": "0", "nozzle_diameter": "0", "printed_time": "0"}"#,
            r#"{"nickname": "a", "machine_model_id": 1, "environment_id": 1, "purchase_price": "0", "nozzle_diameter": "400", "printed_time": "-1"}"#,
            r#"{"nickname": "a", "machine_model_id": 1, "environment_id": 1, "purchase_price": "0", "nozzle_diameter": "400", "printed_time": "0", "purchase_date": "2025-02-30"}"#,
        ] {
            assert!(serde_json::from_str::<Machine>(invalid).is_err(), "{invalid}");
        }
    }

    #[cfg(feature = "serde")]
    #[test]
    fn patches_hold_only_the_fields_sent_each_validated() {
        let kept: MachinePatch = serde_json::from_str(r#"{"printed_time": "12", "state": "broken"}"#).unwrap();
        let cleared: MachinePatch = serde_json::from_str(r#"{"purchase_date": null}"#).unwrap();

        assert_eq!(
            kept,
            MachinePatch {
                printed_time: Some(NonNegative::new(Time::from_hours(12)).unwrap()),
                state: Some(MachineState::Broken),
                ..MachinePatch::default()
            }
        );
        assert_eq!(cleared.purchase_date, Some(None));
        assert!(serde_json::from_str::<MachinePatch>(r#"{"nozzle_diameter": "0"}"#).is_err());
        assert!(serde_json::from_str::<MachinePatch>(r#"{"machine_model_id": null}"#).is_err());
        assert!(serde_json::from_str::<MachinePatch>(r#"{"state": null}"#).is_err());
    }
}
