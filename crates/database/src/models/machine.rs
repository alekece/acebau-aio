//! Machines, their PostgreSQL storage and their figures, such as what an hour of printing on each costs.

use std::num::{NonZeroU32, NonZeroUsize};

use acebau_unit::{Decimal, Exact, InexactError, Length, Price, PricePerTime, Scalar, Time, TimePerPeriod};
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use sqlx::{
    FromRow, Postgres, Row,
    postgres::{PgArguments, PgRow},
    query::QueryAs,
};
use struct_patch::Patch;
use time::Date;

use crate::{
    Apply, Connection, Entity, Error, Executor, Expandable, Expanded, Identity, ReadOnlyRepository, Record, Repository,
    SqlCompat, Transaction, Validated,
    models::{Environment, EnvironmentId, MachineModel, MachineModelId},
    types::{NonBlank, NonNegative, Percentage, Positive},
};

/// The hours in a year of 365 days.
const HOURS_PER_YEAR: u32 = 8760;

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
    pub machine_model: Option<MachineModelId>,
    /// Only the machines in the environment with this identifier.
    pub environment: Option<EnvironmentId>,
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

/// What a machine's figures need beside it: its machine model, its environment and how many machines run in that
/// environment, itself included.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MachineMetadata {
    pub machine_model: MachineModel,
    pub environment: Environment,
    pub machines_in_environment: NonZeroU32,
}

impl Expanded<Machine> {
    /// What an hour of printing on it costs: its electricity and amortization, increased by `overhead_rate`, plus
    /// its share of its environment's fixed costs over the expected printing hours of the machines running there,
    /// itself included.
    ///
    /// Its electricity is its machine model's power consumption at the environment's electricity price. Its
    /// amortization is its purchase price and additional parts over its machine model's average lifetime, plus the
    /// machine model's maintenance cost over its expected printing hours. A machine is expected to print the hours of
    /// a year of 365 days times its environment's usage. A value left undefined counts as 0. The result is exact; it
    /// fails when a divisor is 0.
    pub fn hourly_cost(&self, overhead_rate: NonNegative<Scalar>) -> Result<Exact<PricePerTime>, InexactError> {
        let Self {
            entity: machine,
            metadata:
                MachineMetadata {
                    machine_model,
                    environment,
                    machines_in_environment,
                },
        } = self;

        let hour = Exact::from(Time::from_hours(1));

        let expected_hours =
            Exact::from(TimePerPeriod::from_hours_per_year(HOURS_PER_YEAR)).scaled(environment.usage.value());

        let electricity = Exact::from(*environment.electricity_price)
            .times(Exact::from(*machine_model.power_consumption).during(hour.clone()))
            .checked_per(hour)?;

        let additional_parts = machine.additional_parts.map(|parts| *parts).unwrap_or_default();
        let maintenance_cost = machine_model.maintenance_cost.map(|cost| *cost).unwrap_or_default();
        let fixed_costs = environment.fixed_costs.map(|costs| *costs).unwrap_or_default();
        let purchase = Exact::from(*machine.purchase_price) + Exact::from(additional_parts);

        let amortization = purchase.checked_per(Exact::from(*machine_model.average_lifetime))?
            + Exact::from(maintenance_cost).checked_per(expected_hours.clone())?;

        let shared_hours = expected_hours.scaled(Decimal::from(machines_in_environment.get()));
        let fixed_share = Exact::from(fixed_costs).checked_per(shared_hours)?;

        let machine_costs = electricity + amortization;

        Ok(machine_costs.clone() + machine_costs.scaled(overhead_rate.value()) + fixed_share)
    }

    /// The share of its machine model's average lifetime it has printed, above 1 past it. Carried to ten decimal
    /// places when a decimal cannot hold it; fails when it is too large for a decimal.
    pub fn lifetime_used(&self) -> Result<Scalar, InexactError> {
        Exact::from(*self.entity.printed_time)
            .checked_fraction_of(Exact::from(*self.metadata.machine_model.average_lifetime))?
            .carried()
    }

    /// How much of its machine model's average lifetime it has printed: ageing from the `warning` share, worn out from
    /// the whole of it.
    pub fn lifetime_status(&self, warning: Positive<Percentage>) -> LifetimeStatus {
        let printed = Exact::from(*self.entity.printed_time);
        let lifetime = Exact::from(*self.metadata.machine_model.average_lifetime);

        if printed >= lifetime {
            LifetimeStatus::WornOut
        } else if printed >= lifetime.scaled(warning.value()) {
            LifetimeStatus::Ageing
        } else {
            LifetimeStatus::Sound
        }
    }

    /// The query reading, in nickname order, the machines `filter` keeps, only those of `ids` when set, and at most
    /// `size` of them from the `offset`-th when set, expanded.
    fn query<'q>(
        filter: MachineFilter,
        ids: Option<&'q [MachineId]>,
        offset: usize,
        size: Option<NonZeroUsize>,
    ) -> QueryAs<'q, Postgres, Record<Self>, PgArguments> {
        // The count runs over every machine of the selected machines' environments, so a filtered machine still
        // counts its whole environment.
        sqlx::query_as(
            "WITH selected_machines AS ( \
                 SELECT * FROM machines \
                 WHERE ($1::bigint IS NULL OR machine_model_id = $1) \
                 AND ($2::bigint IS NULL OR environment_id = $2) \
                 AND ($3::bigint[] IS NULL OR id = ANY($3)) \
                 ORDER BY nickname LIMIT $4 OFFSET $5 \
             ), machine_counts AS ( \
                 SELECT environment_id, count(*) AS machines_in_environment \
                 FROM machines \
                 WHERE environment_id IN (SELECT environment_id FROM selected_machines) \
                 GROUP BY environment_id \
             ) \
             SELECT machines.*, machine_counts.machines_in_environment, \
             machine_models.brand, machine_models.name AS machine_model_name, machine_models.power_consumption, \
             machine_models.average_lifetime, machine_models.maintenance_cost, \
             environments.name AS environment_name, environments.electricity_price, environments.usage, \
             environments.fixed_costs, environments.labour_rate \
             FROM selected_machines AS machines \
             JOIN machine_counts ON machine_counts.environment_id = machines.environment_id \
             JOIN machine_models ON machine_models.id = machines.machine_model_id \
             JOIN environments ON environments.id = machines.environment_id \
             ORDER BY machines.nickname",
        )
        .bind(filter.machine_model)
        .bind(filter.environment)
        .bind(ids)
        .bind(size.map(|size| size.get().to_sql()))
        .bind(offset.to_sql())
    }
}

impl FromRow<'_, PgRow> for MachineMetadata {
    fn from_row(row: &PgRow) -> Result<Self, sqlx::Error> {
        let machines_in_environment: i64 = row.try_get("machines_in_environment")?;

        let machines_in_environment = u32::try_from(machines_in_environment)
            .ok()
            .and_then(NonZeroU32::new)
            .ok_or_else(|| sqlx::Error::Decode("the machine count is outside 1 to 2³² - 1".into()))?;

        Ok(Self {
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
        Option<NonBlank> => #[serde(default, deserialize_with = "::serde_with::rust::unwrap_or_skip::deserialize")],
        Option<MachineModelId> => #[serde(default, deserialize_with = "::serde_with::rust::unwrap_or_skip::deserialize")],
        Option<EnvironmentId> => #[serde(default, deserialize_with = "::serde_with::rust::unwrap_or_skip::deserialize")],
        Option<NonNegative<_>> => #[serde(default, deserialize_with = "::serde_with::rust::unwrap_or_skip::deserialize")],
        Option<Positive<_>> => #[serde(default, deserialize_with = "::serde_with::rust::unwrap_or_skip::deserialize")],
        Option<MachineState> => #[serde(default, deserialize_with = "::serde_with::rust::unwrap_or_skip::deserialize")],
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

impl Identity for Machine {
    type Id = MachineId;
}

impl Expandable for Machine {
    type Metadata = MachineMetadata;
}

impl Entity for Machine {
    type Context = ();
    type New = Validated<Self>;
    type Effect = ();
}

impl<C: Connection> ReadOnlyRepository<Machine> for C {
    type Filter = MachineFilter;

    async fn find(&mut self, filter: MachineFilter) -> Result<Vec<Record<Machine>>, Error> {
        let records = sqlx::query_as(
            "SELECT * FROM machines \
             WHERE ($1::bigint IS NULL OR machine_model_id = $1) AND ($2::bigint IS NULL OR environment_id = $2) \
             ORDER BY nickname",
        )
        .bind(filter.machine_model)
        .bind(filter.environment)
        .fetch_all(self.executor())
        .await?;

        Ok(records)
    }

    async fn fetch_by_id(&mut self, id: MachineId) -> Result<Record<Machine>, Error> {
        sqlx::query_as("SELECT * FROM machines WHERE id = $1")
            .bind(id)
            .fetch_optional(self.executor())
            .await?
            .ok_or(Error::NotFound)
    }

    async fn fetch_many(&mut self, ids: &[MachineId]) -> Result<Vec<Record<Machine>>, Error> {
        let records = sqlx::query_as("SELECT * FROM machines WHERE id = ANY($1) ORDER BY nickname")
            .bind(ids)
            .fetch_all(self.executor())
            .await?;

        Ok(records)
    }

    async fn count(&mut self) -> Result<usize, Error> {
        let count = sqlx::query_scalar("SELECT count(*) FROM machines")
            .fetch_one(self.executor())
            .await?;

        usize::from_sql(count)
    }

    async fn fetch_scan(&mut self, offset: usize, size: NonZeroUsize) -> Result<Vec<Record<Machine>>, Error> {
        let records = sqlx::query_as("SELECT * FROM machines ORDER BY nickname LIMIT $1 OFFSET $2")
            .bind(size.get().to_sql())
            .bind(offset.to_sql())
            .fetch_all(self.executor())
            .await?;

        Ok(records)
    }
}

impl<C: Connection> ReadOnlyRepository<Expanded<Machine>> for C {
    type Filter = MachineFilter;

    async fn find(&mut self, filter: MachineFilter) -> Result<Vec<Record<Expanded<Machine>>>, Error> {
        Ok(Expanded::<Machine>::query(filter, None, 0, None)
            .fetch_all(self.executor())
            .await?)
    }

    async fn fetch_by_id(&mut self, id: MachineId) -> Result<Record<Expanded<Machine>>, Error> {
        Expanded::<Machine>::query(MachineFilter::default(), Some(&[id]), 0, None)
            .fetch_optional(self.executor())
            .await?
            .ok_or(Error::NotFound)
    }

    async fn fetch_many(&mut self, ids: &[MachineId]) -> Result<Vec<Record<Expanded<Machine>>>, Error> {
        Ok(Expanded::<Machine>::query(MachineFilter::default(), Some(ids), 0, None)
            .fetch_all(self.executor())
            .await?)
    }

    async fn count(&mut self) -> Result<usize, Error> {
        self.repository::<Machine>().count().await
    }

    async fn fetch_scan(&mut self, offset: usize, size: NonZeroUsize) -> Result<Vec<Record<Expanded<Machine>>>, Error> {
        Ok(
            Expanded::<Machine>::query(MachineFilter::default(), None, offset, Some(size))
                .fetch_all(self.executor())
                .await?,
        )
    }
}

impl Apply for Machine {
    type Patch = MachinePatch;

    async fn apply(self, patch: Self::Patch, _: &mut Transaction<'_>) -> Result<Self, Error> {
        let mut row = self;
        struct_patch::Patch::apply(&mut row, patch);
        Ok(row)
    }
}

impl<C: Connection> Repository<Machine> for C {
    async fn lock(&mut self, id: MachineId) -> Result<Machine, Error> {
        sqlx::query_as("SELECT * FROM machines WHERE id = $1 FOR UPDATE")
            .bind(id)
            .fetch_optional(self.executor())
            .await?
            .ok_or(Error::NotFound)
    }

    async fn insert(&mut self, row: Validated<Machine>) -> Result<Record<Machine>, Error> {
        let mut transaction = self.begin().await?;
        let row = Repository::<Machine>::validate_row(&mut transaction, row.into_inner(), None).await?;
        let id = sqlx::query_scalar(
            "INSERT INTO machines (nickname, machine_model_id, environment_id, purchase_price, additional_parts, \
             nozzle_diameter, purchase_date, printed_time, state) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9) RETURNING id",
        )
        .bind(&row.nickname)
        .bind(row.machine_model_id)
        .bind(row.environment_id)
        .bind(row.purchase_price)
        .bind(row.additional_parts)
        .bind(row.nozzle_diameter)
        .bind(row.purchase_date)
        .bind(row.printed_time)
        .bind(row.state)
        .fetch_one(transaction.executor())
        .await?;
        transaction.commit().await?;

        Ok(Record {
            id,
            data: row.into_inner(),
        })
    }

    async fn update(&mut self, id: MachineId, row: Validated<Machine>) -> Result<(Record<Machine>, ()), Error> {
        let mut transaction = self.begin().await?;
        let row = Repository::<Machine>::validate_row(&mut transaction, row.into_inner(), None).await?;
        let query = "UPDATE machines SET \
                     nickname = $2, \
                     machine_model_id = $3, \
                     environment_id = $4, \
                     purchase_price = $5, \
                     additional_parts = $6, \
                     nozzle_diameter = $7, \
                     purchase_date = $8, \
                     printed_time = $9, \
                     state = $10 \
                     WHERE id = $1";
        let updated = sqlx::query(query)
            .bind(id)
            .bind(&row.nickname)
            .bind(row.machine_model_id)
            .bind(row.environment_id)
            .bind(row.purchase_price)
            .bind(row.additional_parts)
            .bind(row.nozzle_diameter)
            .bind(row.purchase_date)
            .bind(row.printed_time)
            .bind(row.state)
            .execute(transaction.executor())
            .await?;

        if updated.rows_affected() == 0 {
            return Err(Error::NotFound);
        }

        transaction.commit().await?;

        Ok((
            Record {
                id,
                data: row.into_inner(),
            },
            (),
        ))
    }

    async fn delete(&mut self, id: MachineId) -> Result<(), Error> {
        let result = sqlx::query("DELETE FROM machines WHERE id = $1")
            .bind(id)
            .execute(self.executor())
            .await?;

        if result.rows_affected() == 0 {
            return Err(Error::NotFound);
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use acebau_unit::{PeriodUnit, Power, PricePerEnergy, PricePerPeriod, PriceUnit};
    use rust_decimal::dec;
    use sqlx::PgPool;

    use super::*;
    use crate::{
        Database, PageQuery,
        models::Settings,
        testing::{assert_expanded_repository_contract, assert_repository_contract, name, validated},
        types::Percentage,
    };

    /// A machine bought `price` € with `parts` € of parts, having printed `printed` hours.
    fn machine(price: u32, parts: u32, printed: u32) -> Machine {
        Machine {
            nickname: NonBlank::new("Bambi").unwrap(),
            machine_model_id: MachineModelId(1),
            environment_id: EnvironmentId(1),
            purchase_price: NonNegative::new(Price::from_euros(price)).unwrap(),
            additional_parts: Some(NonNegative::new(Price::from_euros(parts)).unwrap()),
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
            maintenance_cost: Some(NonNegative::new(PricePerPeriod::from_euros_per_year(maintenance)).unwrap()),
        }
    }

    /// An environment with electricity at `electricity` €/kWh, `usage` and `fixed` € of costs a month.
    fn environment(electricity: Decimal, usage: Decimal, fixed: u32) -> Environment {
        Environment {
            name: NonBlank::new("Local Lorient").unwrap(),
            electricity_price: NonNegative::new(PricePerEnergy::from_euros_per_kilowatt_hour(electricity)).unwrap(),
            usage: Percentage::new(Scalar::from_number(usage)).unwrap(),
            fixed_costs: Some(
                NonNegative::new(PricePerPeriod::with_units(fixed, PriceUnit::Euro, PeriodUnit::Month)).unwrap(),
            ),
            labour_rate: NonNegative::new(PricePerTime::from_euros_per_hour(20)).unwrap(),
        }
    }

    /// `machine` of `machine_model` in `environment`, among `count` machines running there.
    fn expanded(
        machine: Machine,
        machine_model: MachineModel,
        environment: Environment,
        count: u32,
    ) -> Expanded<Machine> {
        Expanded {
            entity: machine,
            metadata: MachineMetadata {
                machine_model,
                environment,
                machines_in_environment: NonZeroU32::new(count).unwrap(),
            },
        }
    }

    #[test]
    fn hourly_cost_adds_the_machine_and_its_share_of_the_fixed_costs() {
        let bambi = machine(549, 45, 0);
        let p1s = machine_model(110, 21_900, 55);
        let lorient = environment(dec!(0.21), dec!(0.35), 450);
        let overhead = Settings::default().overhead_rate;

        let shared = expanded(bambi.clone(), p1s.clone(), lorient.clone(), 2)
            .hourly_cost(overhead)
            .and_then(|cost| cost.carried())
            .unwrap();
        let alone = expanded(bambi.clone(), p1s.clone(), lorient, 1)
            .hourly_cost(overhead)
            .and_then(|cost| cost.carried())
            .unwrap();

        let machine_only = expanded(bambi, p1s, environment(dec!(0.21), dec!(0.35), 0), 2)
            .hourly_cost(overhead)
            .and_then(|cost| cost.carried())
            .unwrap();

        // (0.11 kW × 0.21 + 594 / 21900 + 55 / 3066) × (1 + 0.3) + 5400 / (2 × 3066), exactly, then carried.
        assert_eq!(shared, PricePerTime::from_euros_per_hour(dec!(0.9692367841)));
        assert_eq!(alone, PricePerTime::from_euros_per_hour(dec!(1.8498630072)));
        assert_eq!(machine_only, PricePerTime::from_euros_per_hour(dec!(0.0886105610)));
        assert_eq!(shared.value().round_dp(2), dec!(0.97));
        assert_eq!(alone.value().round_dp(2), dec!(1.85));
    }

    #[test]
    fn hourly_cost_applies_the_overhead_to_the_machine_but_not_the_fixed_costs() {
        let model = machine_model(100, 8760, 0);
        let overhead = NonNegative::new(Scalar::from_number(1)).unwrap();

        // 0.1 kW × 0.2 + 8760 / 8760 + 0, increased by 100 %.
        assert_eq!(
            expanded(
                machine(8760, 0, 0),
                model.clone(),
                environment(dec!(0.2), dec!(1), 0),
                1
            )
            .hourly_cost(overhead)
            .and_then(|cost| cost.carried()),
            Ok(PricePerTime::from_euros_per_hour(dec!(2.04)))
        );
        // 8760 € a year over 8760 hours, not doubled.
        assert_eq!(
            expanded(machine(0, 0, 0), model, environment(dec!(0), dec!(1), 730), 1)
                .hourly_cost(overhead)
                .and_then(|cost| cost.carried()),
            Ok(PricePerTime::from_euros_per_hour(1))
        );
    }

    #[test]
    fn hourly_cost_counts_undefined_values_as_0() {
        let mut bambi = machine(8760, 0, 0);
        let mut model = machine_model(100, 8760, 0);
        let mut place = environment(dec!(0.2), dec!(1), 0);
        let overhead = NonNegative::new(Scalar::from_number(1)).unwrap();

        bambi.additional_parts = None;
        model.maintenance_cost = None;
        place.fixed_costs = None;

        assert_eq!(
            expanded(bambi, model, place, 1)
                .hourly_cost(overhead)
                .and_then(|cost| cost.carried()),
            Ok(PricePerTime::from_euros_per_hour(dec!(2.04)))
        );
    }

    #[test]
    fn hourly_cost_cannot_be_carried_when_too_large_for_a_decimal() {
        let mut costly = machine(0, 0, 0);
        let model = machine_model(110, 1, 0);

        costly.purchase_price = NonNegative::new(Price::from_euros(Decimal::MAX)).unwrap();

        let costly = expanded(costly, model, environment(dec!(0.21), dec!(0.35), 450), 1);

        assert_eq!(
            costly
                .hourly_cost(Settings::default().overhead_rate)
                .and_then(|cost| cost.carried()),
            Err(InexactError)
        );
        assert_eq!(costly.lifetime_used(), Ok(Scalar::default()));
    }

    #[test]
    fn lifetime_used_is_the_printed_hours_over_the_lifetime_and_can_pass_1() {
        let warning = Settings::default().lifetime_warning;
        let printed = |hours, lifetime| {
            expanded(
                machine(0, 0, hours),
                machine_model(110, lifetime, 0),
                environment(dec!(0.21), dec!(0.35), 450),
                1,
            )
        };

        assert_eq!(
            printed(5_000, 20_000).lifetime_used(),
            Ok(Scalar::from_number(dec!(0.25)))
        );
        assert_eq!(
            printed(30_000, 20_000).lifetime_used(),
            Ok(Scalar::from_number(dec!(1.5)))
        );
        assert_eq!(
            printed(1, 3).lifetime_used(),
            Ok(Scalar::from_number(dec!(0.3333333333)))
        );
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
        let kept: MachinePatch = serde_json::from_str(r#"{"printed_time": "43200", "state": "broken"}"#).unwrap();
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

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn accessors_insert_update_and_read_expanded_machines(pool: PgPool) {
        sqlx::raw_sql(
            "INSERT INTO machine_models (brand, name, power_consumption, average_lifetime) \
             VALUES ('Bambu Lab', 'P1S', 1, 1); \
             INSERT INTO environments (name, electricity_price, usage, labour_rate) \
             VALUES ('Lorient', 0.2, 0.5, 20)",
        )
        .execute(&pool)
        .await
        .unwrap();

        let mut database = Database::from(pool);
        let new = machine(549, 45, 0).validate(&()).unwrap();

        let inserted = database.repository::<Machine>().insert_then_expand(&new).await.unwrap();

        assert_eq!(inserted.entity.nickname, NonBlank::new("Bambi").unwrap());
        assert_eq!(inserted.metadata.machine_model.name, NonBlank::new("P1S").unwrap());
        assert_eq!(inserted.metadata.environment.name, NonBlank::new("Lorient").unwrap());

        let patch = MachinePatch {
            nickname: Some(NonBlank::new("Pool machine").unwrap()),
            ..Default::default()
        };

        let updated = database
            .repository::<Machine>()
            .patch_then_expand(inserted.id, patch)
            .await
            .unwrap();

        assert_eq!(updated.entity.nickname, NonBlank::new("Pool machine").unwrap());

        let fetched = database
            .repository::<Expanded<Machine>>()
            .fetch_by_id(inserted.id)
            .await
            .unwrap();

        assert_eq!(fetched, updated);

        let mut transaction = database.begin().await.unwrap();

        let inserted = transaction
            .repository::<Machine>()
            .insert_then_expand(&new)
            .await
            .unwrap();

        assert_eq!(inserted.metadata.machines_in_environment.get(), 2);

        let patch = MachinePatch {
            nickname: Some(NonBlank::new("Transaction machine").unwrap()),
            ..Default::default()
        };

        let updated = transaction
            .repository::<Machine>()
            .patch_then_expand(inserted.id, patch)
            .await
            .unwrap();

        assert_eq!(updated.entity.nickname, NonBlank::new("Transaction machine").unwrap());

        let fetched = transaction
            .repository::<Expanded<Machine>>()
            .fetch_by_id(inserted.id)
            .await
            .unwrap();

        assert_eq!(fetched, updated);

        transaction.commit().await.unwrap();
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn deleting_a_machine_touches_nothing(pool: PgPool) {
        sqlx::raw_sql(
            "INSERT INTO machine_models (brand, name, power_consumption, average_lifetime) \
             VALUES ('Bambu Lab', 'P1S', 1, 1); \
             INSERT INTO environments (name, electricity_price, usage, labour_rate) \
             VALUES ('Lorient', 0.2, 0.5, 20)",
        )
        .execute(&pool)
        .await
        .unwrap();

        let mut database = Database::from(pool);
        let new = machine(549, 45, 0).validate(&()).unwrap();

        let inserted = database.repository::<Machine>().insert(&new).await.unwrap();

        assert_eq!(
            database
                .repository::<Machine>()
                .deletion_impact(inserted.id)
                .await
                .unwrap(),
            []
        );
        assert!(matches!(
            database.repository::<Machine>().deletion_impact(MachineId(0)).await,
            Err(Error::NotFound)
        ));
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn expanded_machines_are_read_by_their_ids_and_page_by_page(pool: PgPool) {
        sqlx::raw_sql(
            "INSERT INTO machine_models (brand, name, power_consumption, average_lifetime) \
             VALUES ('Bambu Lab', 'P1S', 1, 1); \
             INSERT INTO environments (name, electricity_price, usage, labour_rate) VALUES ('Lorient', 0.2, 0.5, 20)",
        )
        .execute(&pool)
        .await
        .unwrap();

        let ids: Vec<MachineId> = sqlx::query_scalar(
            "INSERT INTO machines (nickname, machine_model_id, environment_id, purchase_price, nozzle_diameter, \
             printed_time) SELECT n, 1, 1, 0, 400, 0 FROM unnest(ARRAY['Bambi', 'Alpha', 'Zeta']) AS n RETURNING id",
        )
        .fetch_all(&pool)
        .await
        .unwrap();

        let mut database = Database::from(pool);
        let page_size = NonZeroUsize::new(2).unwrap();

        let many = database
            .repository::<Expanded<Machine>>()
            .fetch_many(&[ids[2], ids[0], MachineId(0)])
            .await
            .unwrap();

        let first = database
            .repository::<Expanded<Machine>>()
            .fetch_page(PageQuery::Page {
                limit: page_size,
                offset: 0,
            })
            .await
            .unwrap();

        let last = database
            .repository::<Expanded<Machine>>()
            .fetch_page(PageQuery::Page {
                limit: page_size,
                offset: 2,
            })
            .await
            .unwrap();

        let nicknames = |records: &[Record<Expanded<Machine>>]| {
            records
                .iter()
                .map(|record| record.entity.nickname.to_string())
                .collect::<Vec<_>>()
        };

        assert_eq!(nicknames(&many), ["Bambi", "Zeta"]);
        assert_eq!(
            many[0].metadata.machines_in_environment.get(),
            3,
            "the count spans every machine of the environment"
        );
        assert_eq!(nicknames(&first.records), ["Alpha", "Bambi"]);
        assert_eq!(nicknames(&last.records), ["Zeta"]);
        assert_eq!((first.total, last.total), (3, 3));
        assert_eq!((first.next, last.next), (Some(2), None));
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn follows_the_repository_contract(pool: PgPool) {
        let mut database = Database::from(pool);
        let mut places = Vec::new();

        // Each expanded row keeps the same machine count when another machine is deleted.
        for city in ["Brest", "Lorient", "Rennes"] {
            let place = database
                .repository::<Environment>()
                .insert(
                    &Environment {
                        name: name(city),
                        ..environment(dec!(0.2), dec!(0.35), 0)
                    }
                    .validate(&())
                    .unwrap(),
                )
                .await
                .unwrap();

            places.push(place.id);
        }

        let printer = database
            .repository::<MachineModel>()
            .insert(&machine_model(100, 500, 0).validate(&()).unwrap())
            .await
            .unwrap();

        let machines =
            [("Rose", places[0]), ("Vert", places[1]), ("Bleu", places[2])].map(|(nickname, environment_id)| {
                validated(Machine {
                    nickname: name(nickname),
                    machine_model_id: printer.id,
                    environment_id,
                    ..machine(200, 0, 1)
                })
            });

        let rows = assert_repository_contract::<Machine, _, _>(
            &mut database,
            machines,
            Clone::clone,
            || MachinePatch {
                state: Some(MachineState::Maintenance),
                ..Default::default()
            },
            |row| row.state = MachineState::Maintenance,
            |row| &row.nickname,
        )
        .await;

        assert_expanded_repository_contract(&mut database, rows).await;
    }
}
