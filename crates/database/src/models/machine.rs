//! Machines, their PostgreSQL storage and what an hour of printing on each costs.

mod cost;
mod settings;

use std::{future::Future, num::NonZeroU32};

use acebau_unit::{Fraction, Length, Price, PricePerTime, Time};
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use sqlx::{
    FromRow, PgConnection, Postgres, Row,
    postgres::{PgArguments, PgRow},
};
use struct_patch::Patch;
use time::Date;

pub use self::{
    cost::LifetimeStatus,
    settings::{LifetimeWarning, MachineSettings, OverheadFactor, SettingError},
};
use crate::{
    Apply, Database, Entity, Error, Record, Repository, Validated,
    models::{Environment, EnvironmentId, MachineModel, MachineModelId},
    types::{NonBlank, NonNegative, Positive},
};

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

/// A machine with its machine model, its environment and how many machines run in that environment, itself included.
struct MachineWithOwners {
    record: Record<Machine>,
    machine_model: MachineModel,
    environment: Environment,
    machines_in_environment: NonZeroU32,
}

impl MachineWithOwners {
    /// The machine with its figures calculated with `settings`.
    fn report(self, settings: &MachineSettings) -> MachineReport {
        let machine = &self.record.data;

        let hourly_cost = machine
            .hourly_cost(
                &self.machine_model,
                &self.environment,
                self.machines_in_environment,
                settings.overhead_factor,
            )
            .ok();

        MachineReport {
            hourly_cost,
            lifetime_used: machine.lifetime_used(&self.machine_model).ok(),
            lifetime: machine.lifetime_status(&self.machine_model, settings.lifetime_warning),
            record: self.record,
        }
    }
}

impl FromRow<'_, PgRow> for MachineWithOwners {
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

/// The machine operations beyond the generic ones, each answering machines with their figures.
pub trait MachineRepository: Repository<Machine> {
    /// The machines `filter` keeps, ordered by nickname, with their figures calculated with `settings`.
    fn find_machines(
        &self,
        filter: MachineFilter,
        settings: &MachineSettings,
    ) -> impl Future<Output = Result<Vec<MachineReport>, Error>> + Send;

    /// The machine `id` with its figures. Fails with [`Error::NotFound`] when it does not exist.
    fn get_machine(
        &self,
        id: MachineId,
        settings: &MachineSettings,
    ) -> impl Future<Output = Result<MachineReport, Error>> + Send;

    /// Stores a new machine and answers it with its figures, read in the same transaction: it is stored only when
    /// its answer can be read. Fails as [`Repository::insert`] does.
    fn create_machine(
        &self,
        entity: &Validated<Machine>,
        settings: &MachineSettings,
    ) -> impl Future<Output = Result<MachineReport, Error>> + Send;

    /// Patches the machine `id` and answers it with its figures, read in the same transaction: it changes only when
    /// its answer can be read. Fails as [`Repository::update`] does.
    fn update_machine(
        &self,
        id: MachineId,
        patch: MachinePatch,
        settings: &MachineSettings,
    ) -> impl Future<Output = Result<MachineReport, Error>> + Send;
}

impl MachineRepository for Database {
    async fn find_machines(
        &self,
        filter: MachineFilter,
        settings: &MachineSettings,
    ) -> Result<Vec<MachineReport>, Error> {
        let machines = Self::machines_with_owners(filter, None).fetch_all(&self.pool).await?;

        Ok(machines.into_iter().map(|machine| machine.report(settings)).collect())
    }

    async fn get_machine(&self, id: MachineId, settings: &MachineSettings) -> Result<MachineReport, Error> {
        let machine = Self::machines_with_owners(MachineFilter::default(), Some(id))
            .fetch_optional(&self.pool)
            .await?
            .ok_or(Error::NotFound)?;

        Ok(machine.report(settings))
    }

    async fn create_machine(
        &self,
        entity: &Validated<Machine>,
        settings: &MachineSettings,
    ) -> Result<MachineReport, Error> {
        let mut transaction = self.pool.begin().await?;
        let record = Self::insert_machine_in(&mut transaction, entity).await?;

        let machine = Self::machines_with_owners(MachineFilter::default(), Some(record.id))
            .fetch_one(&mut *transaction)
            .await?;

        transaction.commit().await?;

        Ok(machine.report(settings))
    }

    async fn update_machine(
        &self,
        id: MachineId,
        patch: MachinePatch,
        settings: &MachineSettings,
    ) -> Result<MachineReport, Error> {
        let mut transaction = self.pool.begin().await?;

        Self::update_machine_in(&mut transaction, id, patch).await?;

        let machine = Self::machines_with_owners(MachineFilter::default(), Some(id))
            .fetch_one(&mut *transaction)
            .await?;

        transaction.commit().await?;

        Ok(machine.report(settings))
    }
}

impl Database {
    /// The query reading the machines `filter` keeps, or only the machine `id` when set, with their owners.
    fn machines_with_owners(
        filter: MachineFilter,
        id: Option<MachineId>,
    ) -> sqlx::query::QueryAs<'static, Postgres, MachineWithOwners, PgArguments> {
        // The count runs over every machine before the filter, so a filtered machine still counts its whole
        // environment.
        sqlx::query_as(
            "SELECT machines.*, \
             machine_models.brand, machine_models.name AS machine_model_name, machine_models.power_consumption, \
             machine_models.average_lifetime, machine_models.maintenance_cost, \
             environments.name AS environment_name, environments.electricity_price, environments.usage, \
             environments.fixed_costs, environments.labour_rate \
             FROM (SELECT *, count(*) OVER (PARTITION BY environment_id) AS machines_in_environment FROM machines) \
             AS machines \
             JOIN machine_models ON machine_models.id = machines.machine_model_id \
             JOIN environments ON environments.id = machines.environment_id \
             WHERE ($1::bigint IS NULL OR machines.machine_model_id = $1) \
             AND ($2::bigint IS NULL OR machines.environment_id = $2) \
             AND ($3::bigint IS NULL OR machines.id = $3) \
             ORDER BY machines.nickname",
        )
        .bind(filter.machine_model)
        .bind(filter.environment)
        .bind(id)
    }

    async fn insert_machine_in(
        connection: &mut PgConnection,
        entity: &Validated<Machine>,
    ) -> Result<Record<Machine>, Error> {
        let machine: &Machine = entity;

        let id = sqlx::query_scalar(
            "INSERT INTO machines (nickname, machine_model_id, environment_id, purchase_price, additional_parts, \
             nozzle_diameter, purchase_date, printed_time, state) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9) RETURNING id",
        )
        .bind(&machine.nickname)
        .bind(machine.machine_model_id)
        .bind(machine.environment_id)
        .bind(machine.purchase_price)
        .bind(machine.additional_parts)
        .bind(machine.nozzle_diameter)
        .bind(machine.purchase_date)
        .bind(machine.printed_time)
        .bind(machine.state)
        .fetch_one(&mut *connection)
        .await?;

        Ok(Record {
            id,
            data: machine.clone(),
        })
    }

    async fn update_machine_in(
        connection: &mut PgConnection,
        id: MachineId,
        patch: MachinePatch,
    ) -> Result<Record<Machine>, Error> {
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

        let record: Record<Machine> = sqlx::query_as("SELECT * FROM machines WHERE id = $1 FOR UPDATE")
            .bind(id)
            .fetch_optional(&mut *connection)
            .await?
            .ok_or(Error::NotFound)?;

        let validated = patch.apply(record.data).validate()?;
        let machine: &Machine = &validated;

        sqlx::query(query)
            .bind(id)
            .bind(&machine.nickname)
            .bind(machine.machine_model_id)
            .bind(machine.environment_id)
            .bind(machine.purchase_price)
            .bind(machine.additional_parts)
            .bind(machine.nozzle_diameter)
            .bind(machine.purchase_date)
            .bind(machine.printed_time)
            .bind(machine.state)
            .execute(&mut *connection)
            .await?;

        Ok(Record {
            id,
            data: validated.into_inner(),
        })
    }
}

impl Repository<Machine> for Database {
    type Filter = MachineFilter;

    async fn find(&self, filter: MachineFilter) -> Result<Vec<Record<Machine>>, Error> {
        let records = sqlx::query_as(
            "SELECT * FROM machines \
             WHERE ($1::bigint IS NULL OR machine_model_id = $1) AND ($2::bigint IS NULL OR environment_id = $2) \
             ORDER BY nickname",
        )
        .bind(filter.machine_model)
        .bind(filter.environment)
        .fetch_all(&self.pool)
        .await?;

        Ok(records)
    }

    async fn fetch_by_id(&self, id: MachineId) -> Result<Record<Machine>, Error> {
        sqlx::query_as("SELECT * FROM machines WHERE id = $1")
            .bind(id)
            .fetch_optional(&self.pool)
            .await?
            .ok_or(Error::NotFound)
    }

    async fn insert(&self, entity: &Validated<Machine>) -> Result<Record<Machine>, Error> {
        let mut connection = self.pool.acquire().await?;

        Self::insert_machine_in(&mut connection, entity).await
    }

    async fn update(&self, id: MachineId, patch: MachinePatch) -> Result<Record<Machine>, Error> {
        let mut transaction = self.pool.begin().await?;
        let record = Self::update_machine_in(&mut transaction, id, patch).await?;

        transaction.commit().await?;

        Ok(record)
    }

    async fn delete(&self, id: MachineId) -> Result<(), Error> {
        let result = sqlx::query("DELETE FROM machines WHERE id = $1")
            .bind(id)
            .execute(&self.pool)
            .await?;

        if result.rows_affected() == 0 {
            return Err(Error::NotFound);
        }

        Ok(())
    }
}

#[cfg(all(test, feature = "serde"))]
mod tests {
    use time::Month;

    use super::*;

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
            Some(Date::from_calendar_date(2025, Month::March, 14).unwrap())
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
