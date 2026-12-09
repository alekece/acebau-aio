use std::num::NonZeroU32;

use acebau_unit::{
    Decimal, Exact, Fraction, InexactError, PeriodUnit, Power, Price, PricePerEnergy, PricePerPeriod, PricePerTime,
    Time, TimePerPeriod, TimeUnit,
};
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use crate::{LifetimeWarning, OverheadFactor};

/// The hours in a year of 365 days, over which a machine's expected printing hours are counted.
const HOURS_PER_YEAR: u32 = 8760;

/// How far a machine is into its model's lifetime.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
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

/// What a machine's figures are calculated from: values of the machine, its model and its environment. Prices
/// exclude VAT.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MachineInputs {
    /// What the machine was bought for.
    pub purchase_price: Price,
    /// What the parts it needed to start cost.
    pub additional_parts: Price,
    /// The time it has printed.
    pub printed_time: Time,
    /// The average power its model draws while printing.
    pub power: Power,
    /// The printing hours its model is expected to last; a lifetime of 0 makes its figures fail.
    pub lifetime: Time,
    /// What its model costs to maintain.
    pub maintenance: PricePerPeriod,
    /// What electricity costs in its environment.
    pub electricity_price: PricePerEnergy,
    /// The share of time the machines of its environment are expected to print; a usage of 0 makes its hourly cost
    /// fail.
    pub usage: Fraction,
    /// The costs of its environment, shared across the printing hours of the machines there.
    pub fixed_costs: PricePerPeriod,
    /// How many machines run in its environment, itself included.
    pub machines_in_environment: NonZeroU32,
}

impl MachineInputs {
    /// What an hour of printing on the machine costs: its electricity and amortization, multiplied by
    /// `overhead_factor`, plus its share of its environment's fixed costs, spread over the expected printing hours of
    /// the machines in its environment.
    ///
    /// Its electricity is its model's power at the environment's electricity price; its amortization, its purchase
    /// price and additional parts over its model's lifetime, plus its model's yearly maintenance over its expected
    /// printing hours per year. A machine is expected to print the hours in a year times its environment's usage.
    /// Calculated exactly, then carried to ten decimal places when a decimal cannot hold it; fails when it is too
    /// large for a decimal or a divisor is 0.
    pub fn hourly_cost(&self, overhead_factor: OverheadFactor) -> Result<PricePerTime, InexactError> {
        let hour = Exact::from(Time::from_hours(1));

        let expected_hours = Exact::from(TimePerPeriod::with_units(
            HOURS_PER_YEAR,
            TimeUnit::Hour,
            PeriodUnit::Year,
        ))
        .scaled(self.usage.value());

        let electricity = Exact::from(self.electricity_price)
            .over(Exact::from(self.power).during(hour.clone()))
            .checked_per(hour)?;

        let purchase = Exact::from(self.purchase_price) + Exact::from(self.additional_parts);

        let amortization = purchase.checked_per(Exact::from(self.lifetime))?
            + Exact::from(self.maintenance).checked_per(expected_hours.clone())?;

        let shared_hours = expected_hours.scaled(Decimal::from(self.machines_in_environment.get()));
        let fixed_costs = Exact::from(self.fixed_costs).checked_per(shared_hours)?;

        ((electricity + amortization).scaled(overhead_factor.get()) + fixed_costs).carried()
    }

    /// The share of its model's lifetime the machine has printed, which passes 1 once the lifetime is over. Carried
    /// to ten decimal places when a decimal cannot hold it; fails when it is too large for a decimal or the lifetime
    /// is 0.
    pub fn lifetime_used(&self) -> Result<Fraction, InexactError> {
        Exact::from(self.printed_time)
            .checked_fraction_of(Exact::from(self.lifetime))?
            .carried()
    }

    /// How far into its model's lifetime the machine is: ageing from `warning`, worn out from the whole lifetime.
    pub fn lifetime_status(&self, warning: LifetimeWarning) -> LifetimeStatus {
        let printed = Exact::from(self.printed_time);
        let lifetime = Exact::from(self.lifetime);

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
    use acebau_unit::PriceUnit;
    use rust_decimal::dec;

    use super::*;

    /// A machine bought `price` € with `parts` € of parts, having printed `printed` hours, of a model of `power` W
    /// lasting `lifetime` printing hours, maintained for `maintenance` € a year, in an environment with electricity at
    /// `electricity` €/kWh, `usage` and `fixed` € of costs a month, shared by `machines` machines.
    fn inputs(
        price: u32,
        parts: u32,
        printed: u32,
        (power, lifetime, maintenance): (u32, u32, u32),
        (electricity, usage, fixed): (Decimal, Decimal, u32),
        machines: u32,
    ) -> MachineInputs {
        MachineInputs {
            purchase_price: Price::new(price),
            additional_parts: Price::new(parts),
            printed_time: Time::from_hours(printed),
            power: Power::from_watts(power),
            lifetime: Time::from_hours(lifetime),
            maintenance: PricePerPeriod::new(maintenance),
            electricity_price: PricePerEnergy::new(electricity),
            usage: Fraction::new(usage),
            fixed_costs: PricePerPeriod::with_units(fixed, PriceUnit::Euro, PeriodUnit::Month),
            machines_in_environment: NonZeroU32::new(machines).unwrap(),
        }
    }

    #[test]
    fn hourly_cost_adds_the_machine_and_its_share_of_the_fixed_costs() {
        let p1s = (110, 21_900, 55);
        let lorient = (dec!(0.21), dec!(0.35), 450);
        let overhead = OverheadFactor::default();

        let shared = inputs(549, 45, 0, p1s, lorient, 2).hourly_cost(overhead).unwrap();
        let alone = inputs(549, 45, 0, p1s, lorient, 1).hourly_cost(overhead).unwrap();

        let machine_only = inputs(549, 45, 0, p1s, (dec!(0.21), dec!(0.35), 0), 2)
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
        let free_place = (dec!(0.2), dec!(1), 0);
        let rented_place = (dec!(0), dec!(1), 730);
        let overhead = OverheadFactor::new(dec!(2)).unwrap();

        // 0.1 kW × 0.2 + 8760 / 8760 + 0, doubled.
        assert_eq!(
            inputs(8760, 0, 0, (100, 8760, 0), free_place, 1).hourly_cost(overhead),
            Ok(PricePerTime::new(dec!(2.04)))
        );
        // 8760 € a year over 8760 hours, not doubled.
        assert_eq!(
            inputs(0, 0, 0, (100, 8760, 0), rented_place, 1).hourly_cost(overhead),
            Ok(PricePerTime::new(1))
        );
    }

    #[test]
    fn hourly_cost_fails_when_too_large_for_a_decimal() {
        let mut costly = inputs(0, 0, 0, (110, 1, 0), (dec!(0.21), dec!(0.35), 450), 1);

        costly.purchase_price = Price::new(Decimal::MAX);

        assert_eq!(costly.hourly_cost(OverheadFactor::default()), Err(InexactError));
        assert_eq!(costly.lifetime_used(), Ok(Fraction::default()));
    }

    #[test]
    fn lifetime_used_is_the_printed_hours_over_the_lifetime_and_can_pass_1() {
        let p1s = (110, 20_000, 0);
        let place = (dec!(0.21), dec!(0.35), 0);
        let printed = |hours| inputs(0, 0, hours, p1s, place, 1);
        let warning = LifetimeWarning::default();

        assert_eq!(printed(5_000).lifetime_used(), Ok(Fraction::new(dec!(0.25))));
        assert_eq!(printed(30_000).lifetime_used(), Ok(Fraction::new(dec!(1.5))));
        assert_eq!(
            inputs(0, 0, 1, (1, 3, 0), place, 1).lifetime_used(),
            Ok(Fraction::new(dec!(0.3333333333)))
        );
        assert_eq!(printed(15_999).lifetime_status(warning), LifetimeStatus::Sound);
        assert_eq!(printed(16_000).lifetime_status(warning), LifetimeStatus::Ageing);
        assert_eq!(printed(19_999).lifetime_status(warning), LifetimeStatus::Ageing);
        assert_eq!(printed(20_000).lifetime_status(warning), LifetimeStatus::WornOut);
    }
}
