//! Machines and their PostgreSQL storage.

use acebau_unit::{Length, Price, Time};
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use sqlx::PgConnection;
use struct_patch::Patch;
use time::Date;

use crate::{
    Apply, Database, Entity, Error, Record, Repository, Validated,
    models::{Environment, EnvironmentId, MachineModel, MachineModelId},
    types::{NonBlank, NonNegative, Positive},
};

/// Every machine, every machine model and every environment.
pub type MachinesWithOwners = (
    Vec<Record<Machine>>,
    Vec<Record<MachineModel>>,
    Vec<Record<Environment>>,
);

/// A machine with its machine model, its environment and how many machines run in that environment, itself included.
pub type MachineWithOwners = (Record<Machine>, MachineModel, Environment, u32);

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

impl Database {
    /// Every machine, machine model and environment, each ordered as its repository orders it, read in one snapshot
    /// so every machine's machine model and environment are among them.
    pub async fn fetch_machines_with_owners(&self) -> Result<MachinesWithOwners, Error> {
        let mut transaction = self
            .pool
            .begin_with("BEGIN ISOLATION LEVEL REPEATABLE READ READ ONLY")
            .await?;

        let machines = sqlx::query_as("SELECT * FROM machines ORDER BY nickname")
            .fetch_all(&mut *transaction)
            .await?;

        let machine_models = sqlx::query_as("SELECT * FROM machine_models ORDER BY brand, name")
            .fetch_all(&mut *transaction)
            .await?;

        let environments = sqlx::query_as("SELECT * FROM environments ORDER BY name")
            .fetch_all(&mut *transaction)
            .await?;

        transaction.commit().await?;

        Ok((machines, machine_models, environments))
    }

    /// The machine `id` with its owners, read in one snapshot. Fails with [`Error::NotFound`] when it does not exist.
    pub async fn fetch_machine_with_owners(&self, id: MachineId) -> Result<MachineWithOwners, Error> {
        let mut transaction = self
            .pool
            .begin_with("BEGIN ISOLATION LEVEL REPEATABLE READ READ ONLY")
            .await?;

        let record = sqlx::query_as("SELECT * FROM machines WHERE id = $1")
            .bind(id)
            .fetch_optional(&mut *transaction)
            .await?
            .ok_or(Error::NotFound)?;

        let machine = Self::with_owners(&mut transaction, record).await?;

        transaction.commit().await?;

        Ok(machine)
    }

    /// Stores a new machine and reads it with its owners in the same transaction, so it is stored only when it can be
    /// read back. Fails as [`Repository::insert`] does.
    pub async fn insert_machine(&self, entity: &Validated<Machine>) -> Result<MachineWithOwners, Error> {
        let mut transaction = self.pool.begin().await?;
        let record = Self::insert_machine_in(&mut transaction, entity).await?;
        let machine = Self::with_owners(&mut transaction, record).await?;

        transaction.commit().await?;

        Ok(machine)
    }

    /// Patches the machine `id` and reads it with its owners in the same transaction, so it changes only when it can
    /// be read back. Fails as [`Repository::update`] does.
    pub async fn update_machine(&self, id: MachineId, patch: MachinePatch) -> Result<MachineWithOwners, Error> {
        let mut transaction = self.pool.begin().await?;
        let record = Self::update_machine_in(&mut transaction, id, patch).await?;
        let machine = Self::with_owners(&mut transaction, record).await?;

        transaction.commit().await?;

        Ok(machine)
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

    /// `record` with its machine model, its environment and how many machines run there, read through `connection`.
    async fn with_owners(connection: &mut PgConnection, record: Record<Machine>) -> Result<MachineWithOwners, Error> {
        let machine_model: Record<MachineModel> = sqlx::query_as("SELECT * FROM machine_models WHERE id = $1")
            .bind(record.data.machine_model_id)
            .fetch_one(&mut *connection)
            .await?;

        let environment: Record<Environment> = sqlx::query_as("SELECT * FROM environments WHERE id = $1")
            .bind(record.data.environment_id)
            .fetch_one(&mut *connection)
            .await?;

        let machines_in_environment: i64 =
            sqlx::query_scalar("SELECT count(*) FROM machines WHERE environment_id = $1")
                .bind(record.data.environment_id)
                .fetch_one(&mut *connection)
                .await?;

        // A count of machines never reaches 2³² machines.
        let machines_in_environment = u32::try_from(machines_in_environment).unwrap_or(u32::MAX);

        Ok((record, machine_model.data, environment.data, machines_in_environment))
    }
}

impl Repository<Machine> for Database {
    async fn fetch_all(&self) -> Result<Vec<Record<Machine>>, Error> {
        let records = sqlx::query_as("SELECT * FROM machines ORDER BY nickname")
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
