use std::num::NonZeroU32;

use acebau_unit::{
    Decimal, Exact, Fraction, InexactError, Length, PeriodUnit, Price, PricePerTime, Time, TimePerPeriod, TimeUnit,
};
#[cfg(feature = "serde")]
use serde::{Deserialize, Deserializer, Serialize};
use time::Date;

use crate::{
    Environment, EnvironmentId, LifetimeWarning, MachineSettings, Model, ModelId, Name, NonNegative, OverheadFactor,
    Positive, Record,
};

/// The hours in a year of 365 days, over which a machine's expected printing hours are counted.
const HOURS_PER_YEAR: u32 = 8760;

/// The identifier of a machine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(transparent))]
#[cfg_attr(feature = "sqlx", derive(sqlx::Type), sqlx(transparent))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct MachineId(pub i64);

/// A physical printer of a model, running in an environment. Prices exclude VAT.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "sqlx", derive(sqlx::FromRow))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct Machine {
    pub id: MachineId,
    /// Unique among machines.
    pub nickname: Name,
    /// The model it is.
    pub model_id: ModelId,
    /// The environment it runs in.
    pub environment_id: EnvironmentId,
    /// What it was bought for, at least 0.
    pub purchase_price: NonNegative<Price>,
    /// What the parts it needed to start, such as a build plate, cost, at least 0.
    pub additional_parts: NonNegative<Price>,
    /// The diameter of its nozzle, above 0.
    pub nozzle_diameter: Positive<Length>,
    /// When it was bought, if known.
    #[cfg_attr(feature = "utoipa", schema(required = true))]
    pub purchase_date: Option<Date>,
    /// The time it has printed, read from the printer, at least 0.
    pub printed_time: NonNegative<Time>,
    /// Changed on its own, never with its other fields.
    pub state: MachineState,
}

impl Record for Machine {
    type Changeset = MachineChangeset;
    type Id = MachineId;
    type New = NewMachine;

    fn id(&self) -> MachineId {
        self.id
    }
}

/// A machine to create, available. Prices exclude VAT.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Deserialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct NewMachine {
    /// Unique among machines.
    pub nickname: Name,
    /// The model it is.
    pub model_id: ModelId,
    /// The environment it runs in.
    pub environment_id: EnvironmentId,
    /// What it was bought for, at least 0.
    pub purchase_price: NonNegative<Price>,
    /// What the parts it needed to start, such as a build plate, cost, at least 0; 0 when omitted.
    #[cfg_attr(feature = "serde", serde(default))]
    #[cfg_attr(feature = "utoipa", schema(default = "0"))]
    pub additional_parts: NonNegative<Price>,
    /// The diameter of its nozzle, above 0.
    pub nozzle_diameter: Positive<Length>,
    /// When it was bought, if known.
    pub purchase_date: Option<Date>,
    /// The time it has printed, read from the printer, at least 0.
    pub printed_time: NonNegative<Time>,
}

/// The fields of a machine to change; those left out keep their value. Its state changes on its own. Prices
/// exclude VAT.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Deserialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct MachineChangeset {
    /// Unique among machines.
    #[cfg_attr(feature = "utoipa", schema(nullable = false))]
    pub nickname: Option<Name>,
    /// The model it is.
    #[cfg_attr(feature = "utoipa", schema(nullable = false))]
    pub model_id: Option<ModelId>,
    /// The environment it runs in.
    #[cfg_attr(feature = "utoipa", schema(nullable = false))]
    pub environment_id: Option<EnvironmentId>,
    /// What it was bought for, at least 0.
    #[cfg_attr(feature = "utoipa", schema(nullable = false))]
    pub purchase_price: Option<NonNegative<Price>>,
    /// What the parts it needed to start cost, at least 0.
    #[cfg_attr(feature = "utoipa", schema(nullable = false))]
    pub additional_parts: Option<NonNegative<Price>>,
    /// The diameter of its nozzle, above 0.
    #[cfg_attr(feature = "utoipa", schema(nullable = false))]
    pub nozzle_diameter: Option<Positive<Length>>,
    /// When it was bought; null forgets it.
    #[cfg_attr(feature = "serde", serde(default, deserialize_with = "deserialize_present"))]
    #[cfg_attr(feature = "utoipa", schema(value_type = Option<Date>))]
    pub purchase_date: Option<Option<Date>>,
    /// The time it has printed, read from the printer, at least 0.
    #[cfg_attr(feature = "utoipa", schema(nullable = false))]
    pub printed_time: Option<NonNegative<Time>>,
}

/// Reads a field that is present, even as null, as `Some`; a field left out stays `None` through `serde(default)`.
#[cfg(feature = "serde")]
fn deserialize_present<'de, T: Deserialize<'de>, D: Deserializer<'de>>(deserializer: D) -> Result<Option<T>, D::Error> {
    T::deserialize(deserializer).map(Some)
}

impl Machine {
    /// What an hour of printing on it costs: its electricity and amortization, multiplied by `overhead_factor`, plus
    /// its share of its environment's fixed costs, spread over the expected printing hours of the
    /// `machines_in_environment`, itself included.
    ///
    /// Its electricity is its model's power at the environment's electricity price; its amortization, its purchase
    /// price and additional parts over its model's lifetime, plus its model's yearly maintenance over its expected
    /// printing hours per year. A machine is expected to print the hours in a year times its environment's
    /// utilization. Calculated exactly, then carried to ten decimal places when a decimal cannot hold it; fails only
    /// when it is too large for a decimal.
    pub fn hourly_cost(
        &self,
        model: &Model,
        environment: &Environment,
        machines_in_environment: NonZeroU32,
        overhead_factor: OverheadFactor,
    ) -> Result<PricePerTime, InexactError> {
        let hour = Exact::from(Time::from_hours(1));
        let expected_hours = Exact::from(TimePerPeriod::with_units(
            HOURS_PER_YEAR,
            TimeUnit::Hour,
            PeriodUnit::Year,
        ))
        .scaled(environment.utilization.get().value());

        let electricity = Exact::from(environment.electricity_price.get())
            .over(Exact::from(model.power.get()).during(hour.clone()))
            .checked_per(hour)?;

        let purchase = Exact::from(self.purchase_price.get()) + Exact::from(self.additional_parts.get());
        let amortization = purchase.checked_per(Exact::from(model.lifetime.get()))?
            + Exact::from(model.maintenance.get()).checked_per(expected_hours.clone())?;

        let shared_hours = expected_hours.scaled(Decimal::from(machines_in_environment.get()));
        let fixed_costs = Exact::from(environment.fixed_costs.get()).checked_per(shared_hours)?;

        ((electricity + amortization).scaled(overhead_factor.get()) + fixed_costs).carried()
    }

    /// The share of its model's lifetime it has printed, which passes 1 once the lifetime is over. Carried to ten
    /// decimal places when a decimal cannot hold it; fails only when it is too large for a decimal.
    pub fn lifetime_used(&self, model: &Model) -> Result<Fraction, InexactError> {
        Exact::from(self.printed_time.get())
            .checked_fraction_of(Exact::from(model.lifetime.get()))?
            .carried()
    }

    /// How far into its model's lifetime it is: ageing from `warning`, worn out from the whole lifetime.
    pub fn lifetime_status(&self, model: &Model, warning: LifetimeWarning) -> LifetimeStatus {
        let printed = Exact::from(self.printed_time.get());
        let lifetime = Exact::from(model.lifetime.get());

        if printed >= lifetime {
            LifetimeStatus::WornOut
        } else if printed >= lifetime.scaled(warning.get().value()) {
            LifetimeStatus::Ageing
        } else {
            LifetimeStatus::Sound
        }
    }
}

/// Whether a machine can print: only an available one is used for production, but every machine shares its
/// environment's fixed costs. A new machine is available.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "lowercase"))]
#[cfg_attr(
    feature = "sqlx",
    derive(sqlx::Type),
    sqlx(type_name = "machine_state", rename_all = "lowercase")
)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema), schema(rename_all = "lowercase"))]
pub enum MachineState {
    #[default]
    Available,
    Maintenance,
    Broken,
}

/// How far a machine is into its model's lifetime.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "snake_case"))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema), schema(rename_all = "snake_case"))]
pub enum LifetimeStatus {
    /// Below the share of its lifetime set as the warning.
    Sound,
    /// From the share set as the warning, until its whole lifetime.
    Ageing,
    /// Past its whole lifetime.
    WornOut,
}

/// A stored machine with what its figures are calculated from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MachineSetup {
    pub machine: Machine,
    pub model: Model,
    pub environment: Environment,
    /// How many machines run in its environment, itself included, sharing the environment's fixed costs.
    pub machines_in_environment: NonZeroU32,
}

impl MachineSetup {
    /// The machine with its figures, calculated with `settings`.
    pub fn report(self, settings: MachineSettings) -> MachineReport {
        let Self {
            machine,
            model,
            environment,
            machines_in_environment,
        } = self;

        MachineReport {
            hourly_cost: machine
                .hourly_cost(&model, &environment, machines_in_environment, settings.overhead_factor)
                .ok(),
            lifetime_used: machine.lifetime_used(&model).ok(),
            lifetime: machine.lifetime_status(&model, settings.lifetime_warning),
            machine,
        }
    }
}

/// A machine as it is shown: the machine and its figures, calculated each time it is read, never entered.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct MachineReport {
    #[cfg_attr(feature = "serde", serde(flatten))]
    pub machine: Machine,
    /// What an hour of printing on it costs, excluding VAT; null when too large to be calculated.
    #[cfg_attr(feature = "utoipa", schema(required = true))]
    pub hourly_cost: Option<PricePerTime>,
    /// The share of its model's lifetime it has printed, which passes 1 once the lifetime is over; null when too
    /// large to be calculated.
    #[cfg_attr(feature = "utoipa", schema(required = true))]
    pub lifetime_used: Option<Fraction>,
    pub lifetime: LifetimeStatus,
}

#[cfg(test)]
mod tests {
    use acebau_unit::{Power, PricePerEnergy, PricePerPeriod, PriceUnit};
    use rust_decimal::dec;
    use time::Month;

    use super::*;
    use crate::Utilization;

    /// A valid model of `power` W, lasting `lifetime` printing hours, maintained for `maintenance` € a year.
    fn model(power: u32, lifetime: u32, maintenance: u32) -> Model {
        Model {
            id: ModelId(1),
            brand: Name::new("Brand").unwrap(),
            name: Name::new("Model").unwrap(),
            power: Positive::new(Power::from_watts(power)).unwrap(),
            lifetime: Positive::new(Time::from_hours(lifetime)).unwrap(),
            maintenance: NonNegative::new(PricePerPeriod::new(maintenance)).unwrap(),
        }
    }

    /// A valid environment with electricity at `electricity` €/kWh, `utilization` and `fixed` € of costs a month.
    fn environment(electricity: Decimal, utilization: Decimal, fixed: u32) -> Environment {
        Environment {
            id: EnvironmentId(1),
            name: Name::new("Environment").unwrap(),
            electricity_price: NonNegative::new(PricePerEnergy::new(electricity)).unwrap(),
            utilization: Utilization::new(Fraction::new(utilization)).unwrap(),
            fixed_costs: NonNegative::new(PricePerPeriod::with_units(fixed, PriceUnit::Euro, PeriodUnit::Month))
                .unwrap(),
            labour_rate: NonNegative::default(),
        }
    }

    /// A valid machine bought `price` € with `parts` € of parts, having printed `printed` hours.
    fn machine(price: u32, parts: u32, printed: u32) -> Machine {
        Machine {
            id: MachineId(1),
            nickname: Name::new("Machine").unwrap(),
            model_id: ModelId(1),
            environment_id: EnvironmentId(1),
            purchase_price: NonNegative::new(Price::new(price)).unwrap(),
            additional_parts: NonNegative::new(Price::new(parts)).unwrap(),
            nozzle_diameter: Positive::new(Length::new(400)).unwrap(),
            purchase_date: None,
            printed_time: NonNegative::new(Time::from_hours(printed)).unwrap(),
            state: MachineState::default(),
        }
    }

    fn machines(count: u32) -> NonZeroU32 {
        NonZeroU32::new(count).unwrap()
    }

    #[test]
    fn hourly_cost_adds_the_machine_and_its_share_of_the_fixed_costs() {
        let p1s = model(110, 21_900, 55);
        let lorient = environment(dec!(0.21), dec!(0.35), 450);
        let bambi = machine(549, 45, 0);
        let overhead = OverheadFactor::default();

        let shared = bambi.hourly_cost(&p1s, &lorient, machines(2), overhead).unwrap();
        let alone = bambi.hourly_cost(&p1s, &lorient, machines(1), overhead).unwrap();
        let machine_only = bambi
            .hourly_cost(&p1s, &environment(dec!(0.21), dec!(0.35), 0), machines(2), overhead)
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
        let free_place = environment(dec!(0.2), dec!(1), 0);
        let rented_place = environment(dec!(0), dec!(1), 730);
        let bought = machine(8760, 0, 0);
        let overhead = OverheadFactor::new(dec!(2)).unwrap();

        // 0.1 kW × 0.2 + 8760 / 8760 + 0, doubled.
        assert_eq!(
            bought.hourly_cost(&model(100, 8760, 0), &free_place, machines(1), overhead),
            Ok(PricePerTime::new(dec!(2.04)))
        );
        // 8760 € a year over 8760 hours, not doubled.
        assert_eq!(
            machine(0, 0, 0).hourly_cost(&model(100, 8760, 0), &rented_place, machines(1), overhead),
            Ok(PricePerTime::new(1))
        );
    }

    #[test]
    fn lifetime_used_is_the_printed_hours_over_the_lifetime_and_can_pass_1() {
        let p1s = model(110, 20_000, 0);
        let warning = LifetimeWarning::default();

        assert_eq!(machine(0, 0, 5_000).lifetime_used(&p1s), Ok(Fraction::new(dec!(0.25))));
        assert_eq!(machine(0, 0, 30_000).lifetime_used(&p1s), Ok(Fraction::new(dec!(1.5))));
        assert_eq!(
            machine(0, 0, 1).lifetime_used(&model(1, 3, 0)),
            Ok(Fraction::new(dec!(0.3333333333)))
        );
        assert_eq!(
            machine(0, 0, 15_999).lifetime_status(&p1s, warning),
            LifetimeStatus::Sound
        );
        assert_eq!(
            machine(0, 0, 16_000).lifetime_status(&p1s, warning),
            LifetimeStatus::Ageing
        );
        assert_eq!(
            machine(0, 0, 19_999).lifetime_status(&p1s, warning),
            LifetimeStatus::Ageing
        );
        assert_eq!(
            machine(0, 0, 20_000).lifetime_status(&p1s, warning),
            LifetimeStatus::WornOut
        );
    }

    #[test]
    fn reports_leave_out_a_figure_too_large_to_calculate() {
        let mut costly = machine(0, 0, 0);

        costly.purchase_price = NonNegative::new(Price::new(Decimal::MAX)).unwrap();

        let report = MachineSetup {
            machine: costly,
            model: model(110, 1, 0),
            environment: environment(dec!(0.21), dec!(0.35), 450),
            machines_in_environment: machines(1),
        }
        .report(MachineSettings::default());

        assert_eq!(report.machine.state, MachineState::Available);
        assert_eq!(report.hourly_cost, None);
        assert_eq!(report.lifetime_used, Some(Fraction::default()));
        assert_eq!(report.lifetime, LifetimeStatus::Sound);
    }

    #[cfg(feature = "serde")]
    #[test]
    fn new_machines_deserialize_only_when_valid_with_additional_parts_defaulting_to_0() {
        let machine: NewMachine = serde_json::from_str(
            r#"{"nickname": " Bambi ", "model_id": 1, "environment_id": 2, "purchase_price": "549",
                "nozzle_diameter": "400", "purchase_date": "2025-03-14", "printed_time": "8000"}"#,
        )
        .unwrap();

        assert_eq!(machine.nickname.as_str(), "Bambi");
        assert_eq!(machine.environment_id, EnvironmentId(2));
        assert_eq!(machine.additional_parts.get(), Price::default());
        assert_eq!(
            machine.purchase_date,
            Some(Date::from_calendar_date(2025, Month::March, 14).unwrap())
        );

        for invalid in [
            r#"{"nickname": " ", "model_id": 1, "environment_id": 1, "purchase_price": "0", "nozzle_diameter": "400", "printed_time": "0"}"#,
            r#"{"nickname": "a", "model_id": 1, "environment_id": 1, "purchase_price": "-1", "nozzle_diameter": "400", "printed_time": "0"}"#,
            r#"{"nickname": "a", "model_id": 1, "environment_id": 1, "purchase_price": "0", "additional_parts": "-1", "nozzle_diameter": "400", "printed_time": "0"}"#,
            r#"{"nickname": "a", "model_id": 1, "environment_id": 1, "purchase_price": "0", "nozzle_diameter": "0", "printed_time": "0"}"#,
            r#"{"nickname": "a", "model_id": 1, "environment_id": 1, "purchase_price": "0", "nozzle_diameter": "400", "printed_time": "-1"}"#,
            r#"{"nickname": "a", "model_id": 1, "environment_id": 1, "purchase_price": "0", "nozzle_diameter": "400", "printed_time": "0", "purchase_date": "2025-02-30"}"#,
        ] {
            assert!(serde_json::from_str::<NewMachine>(invalid).is_err(), "{invalid}");
        }
    }

    #[cfg(feature = "serde")]
    #[test]
    fn changesets_tell_a_purchase_date_left_out_from_one_cleared() {
        let kept: MachineChangeset = serde_json::from_str(r#"{"printed_time": "12"}"#).unwrap();
        let cleared: MachineChangeset = serde_json::from_str(r#"{"purchase_date": null}"#).unwrap();
        let set: MachineChangeset = serde_json::from_str(r#"{"purchase_date": "2025-03-14"}"#).unwrap();

        assert_eq!(kept.purchase_date, None);
        assert_eq!(kept.printed_time, Some(NonNegative::new(Time::from_hours(12)).unwrap()));
        assert_eq!(cleared.purchase_date, Some(None));
        assert_eq!(
            set.purchase_date,
            Some(Some(Date::from_calendar_date(2025, Month::March, 14).unwrap()))
        );
        assert!(serde_json::from_str::<MachineChangeset>(r#"{"nozzle_diameter": "0"}"#).is_err());
    }
}
