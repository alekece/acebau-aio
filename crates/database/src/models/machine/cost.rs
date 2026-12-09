use std::num::NonZeroU32;

use acebau_unit::{Decimal, Exact, Fraction, InexactError, PeriodUnit, PricePerTime, Time, TimePerPeriod, TimeUnit};
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use crate::models::{Environment, LifetimeWarning, Machine, MachineModel, OverheadFactor};

/// The hours in a year of 365 days.
const HOURS_PER_YEAR: u32 = 8760;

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

impl Machine {
    /// What an hour of printing on it costs: its electricity and amortization, multiplied by `overhead_factor`, plus
    /// its share of its environment's fixed costs over the expected printing hours of the `machines_in_environment`,
    /// itself included.
    ///
    /// Its electricity is its machine model's power consumption at the environment's electricity price. Its
    /// amortization is its purchase price and additional parts over its machine model's average lifetime, plus the
    /// machine model's maintenance cost over its expected printing hours. A machine is expected to print the hours of
    /// a year of 365 days times its environment's usage. A value left undefined counts as 0. The result is exact,
    /// carried to ten decimal places when a decimal cannot hold it; it fails when it is too large for a decimal or a
    /// divisor is 0.
    pub fn hourly_cost(
        &self,
        machine_model: &MachineModel,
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
        .scaled(environment.usage.get().value());

        let electricity = Exact::from(environment.electricity_price.get())
            .over(Exact::from(machine_model.power_consumption.get()).during(hour.clone()))
            .checked_per(hour)?;

        let additional_parts = self.additional_parts.map(|parts| parts.get()).unwrap_or_default();
        let maintenance_cost = machine_model
            .maintenance_cost
            .map(|cost| cost.get())
            .unwrap_or_default();
        let fixed_costs = environment.fixed_costs.map(|costs| costs.get()).unwrap_or_default();
        let purchase = Exact::from(self.purchase_price.get()) + Exact::from(additional_parts);

        let amortization = purchase.checked_per(Exact::from(machine_model.average_lifetime.get()))?
            + Exact::from(maintenance_cost).checked_per(expected_hours.clone())?;

        let shared_hours = expected_hours.scaled(Decimal::from(machines_in_environment.get()));
        let fixed_share = Exact::from(fixed_costs).checked_per(shared_hours)?;

        ((electricity + amortization).scaled(overhead_factor.get()) + fixed_share).carried()
    }

    /// The share of its machine model's average lifetime it has printed, above 1 past it. Carried to ten decimal
    /// places when a decimal cannot hold it; fails when it is too large for a decimal.
    pub fn lifetime_used(&self, machine_model: &MachineModel) -> Result<Fraction, InexactError> {
        Exact::from(self.printed_time.get())
            .checked_fraction_of(Exact::from(machine_model.average_lifetime.get()))?
            .carried()
    }

    /// How much of its machine model's average lifetime it has printed: ageing from the `warning` share, worn out from
    /// the whole of it.
    pub fn lifetime_status(&self, machine_model: &MachineModel, warning: LifetimeWarning) -> LifetimeStatus {
        let printed = Exact::from(self.printed_time.get());
        let lifetime = Exact::from(machine_model.average_lifetime.get());

        if printed >= lifetime {
            LifetimeStatus::WornOut
        } else if printed >= lifetime.scaled(warning.get().value()) {
            LifetimeStatus::Ageing
        } else {
            LifetimeStatus::Sound
        }
    }
}

#[cfg(test)]
mod tests {
    use acebau_unit::{Length, Power, Price, PricePerEnergy, PricePerPeriod, PricePerTime, PriceUnit};
    use rust_decimal::dec;

    use super::*;
    use crate::{
        models::{EnvironmentId, MachineModelId, MachineState},
        types::{NonBlank, NonNegative, Percentage, Positive},
    };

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

    fn machines(count: u32) -> NonZeroU32 {
        NonZeroU32::new(count).unwrap()
    }

    #[test]
    fn hourly_cost_adds_the_machine_and_its_share_of_the_fixed_costs() {
        let bambi = machine(549, 45, 0);
        let p1s = machine_model(110, 21_900, 55);
        let lorient = environment(dec!(0.21), dec!(0.35), 450);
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
        let model = machine_model(100, 8760, 0);
        let overhead = OverheadFactor::new(dec!(2)).unwrap();

        // 0.1 kW × 0.2 + 8760 / 8760 + 0, doubled.
        assert_eq!(
            machine(8760, 0, 0).hourly_cost(&model, &environment(dec!(0.2), dec!(1), 0), machines(1), overhead),
            Ok(PricePerTime::new(dec!(2.04)))
        );
        // 8760 € a year over 8760 hours, not doubled.
        assert_eq!(
            machine(0, 0, 0).hourly_cost(&model, &environment(dec!(0), dec!(1), 730), machines(1), overhead),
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
            bambi.hourly_cost(&model, &place, machines(1), overhead),
            Ok(PricePerTime::new(dec!(2.04)))
        );
    }

    #[test]
    fn hourly_cost_fails_when_too_large_for_a_decimal() {
        let mut costly = machine(0, 0, 0);
        let model = machine_model(110, 1, 0);

        costly.purchase_price = NonNegative::new(Price::new(Decimal::MAX)).unwrap();

        assert_eq!(
            costly.hourly_cost(
                &model,
                &environment(dec!(0.21), dec!(0.35), 450),
                machines(1),
                OverheadFactor::default()
            ),
            Err(InexactError)
        );
        assert_eq!(costly.lifetime_used(&model), Ok(Fraction::default()));
    }

    #[test]
    fn lifetime_used_is_the_printed_hours_over_the_lifetime_and_can_pass_1() {
        let p1s = machine_model(110, 20_000, 0);
        let warning = LifetimeWarning::default();
        let printed = |hours| machine(0, 0, hours);

        assert_eq!(printed(5_000).lifetime_used(&p1s), Ok(Fraction::new(dec!(0.25))));
        assert_eq!(printed(30_000).lifetime_used(&p1s), Ok(Fraction::new(dec!(1.5))));
        assert_eq!(
            printed(1).lifetime_used(&machine_model(1, 3, 0)),
            Ok(Fraction::new(dec!(0.3333333333)))
        );
        assert_eq!(printed(15_999).lifetime_status(&p1s, warning), LifetimeStatus::Sound);
        assert_eq!(printed(16_000).lifetime_status(&p1s, warning), LifetimeStatus::Ageing);
        assert_eq!(printed(19_999).lifetime_status(&p1s, warning), LifetimeStatus::Ageing);
        assert_eq!(printed(20_000).lifetime_status(&p1s, warning), LifetimeStatus::WornOut);
    }
}
