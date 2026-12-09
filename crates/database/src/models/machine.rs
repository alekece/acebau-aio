//! Machines and their PostgreSQL storage.

use std::collections::{BTreeSet, HashMap};

use acebau_unit::{Length, Price, Time};
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use struct_patch::Patch;
use time::Date;

use crate::{
    Apply, Database, Entity, Error, Record, Repository, Validated,
    models::{Environment, EnvironmentId, MachineModel, MachineModelId},
    types::{NonBlank, NonNegative, Positive},
};

/// Every machine with its state, every machine model and every environment.
pub type MachinesWithOwners = (
    Vec<(Record<Machine>, MachineState)>,
    Vec<Record<MachineModel>>,
    Vec<Record<Environment>>,
);

/// The identifier of a machine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, sqlx::Type)]
#[sqlx(transparent)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(transparent))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct MachineId(pub i64);

/// Whether a machine can print: only an available one is used for production, but every machine shares its
/// environment's fixed costs. A new machine is available, and its state changes apart from its fields.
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

/// What machines belong to: deleting it deletes them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MachineOwner {
    MachineModel(MachineModelId),
    Environment(EnvironmentId),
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
}

impl Entity for Machine {
    type Id = MachineId;
    type Patch = MachinePatch;
}

impl Database {
    /// Every machine with its state, machine model and environment, each ordered as its repository orders it, read
    /// in one snapshot so every machine's machine model and environment are among them.
    pub async fn fetch_machines_with_owners(&self) -> Result<MachinesWithOwners, Error> {
        let mut transaction = self
            .pool
            .begin_with("BEGIN ISOLATION LEVEL REPEATABLE READ READ ONLY")
            .await?;

        let records: Vec<Record<Machine>> = sqlx::query_as("SELECT * FROM machines ORDER BY nickname")
            .fetch_all(&mut *transaction)
            .await?;

        let states: HashMap<MachineId, MachineState> = sqlx::query_as("SELECT id, state FROM machines")
            .fetch_all(&mut *transaction)
            .await?
            .into_iter()
            .collect();

        let machine_models = sqlx::query_as("SELECT * FROM machine_models ORDER BY brand, name")
            .fetch_all(&mut *transaction)
            .await?;

        let environments = sqlx::query_as("SELECT * FROM environments ORDER BY name")
            .fetch_all(&mut *transaction)
            .await?;

        transaction.commit().await?;

        let machines = records
            .into_iter()
            .map(|record| {
                let state = states.get(&record.id).copied().unwrap_or_default();

                (record, state)
            })
            .collect();

        Ok((machines, machine_models, environments))
    }

    /// Changes the state of the machine `id`, and only its state. Fails with [`Error::NotFound`] when it does not
    /// exist.
    pub async fn update_machine_state(&self, id: MachineId, state: MachineState) -> Result<(), Error> {
        let result = sqlx::query("UPDATE machines SET state = $2 WHERE id = $1")
            .bind(id)
            .bind(state)
            .execute(&self.pool)
            .await?;

        if result.rows_affected() == 0 {
            return Err(Error::NotFound);
        }

        Ok(())
    }

    /// Deletes `owner` for good with its machines, provided they are still exactly the `confirmed` ones. Fails with
    /// [`Error::NotFound`] when it does not exist, and with [`Error::MachinesChanged`], deleting nothing, when its
    /// machines differ from the confirmed ones.
    pub async fn delete_with_machines(
        &self,
        owner: MachineOwner,
        confirmed: &BTreeSet<MachineId>,
    ) -> Result<(), Error> {
        let (id, lock, attached, delete) = match owner {
            MachineOwner::MachineModel(MachineModelId(id)) => (
                id,
                "SELECT 1 FROM machine_models WHERE id = $1 FOR UPDATE",
                "SELECT id FROM machines WHERE machine_model_id = $1",
                "DELETE FROM machine_models WHERE id = $1",
            ),
            MachineOwner::Environment(EnvironmentId(id)) => (
                id,
                "SELECT 1 FROM environments WHERE id = $1 FOR UPDATE",
                "SELECT id FROM machines WHERE environment_id = $1",
                "DELETE FROM environments WHERE id = $1",
            ),
        };

        let mut transaction = self.pool.begin().await?;

        // Locking the owner keeps machines from joining it until the deletion ends.
        sqlx::query_scalar::<_, i32>(lock)
            .bind(id)
            .fetch_optional(&mut *transaction)
            .await?
            .ok_or(Error::NotFound)?;

        let attached: BTreeSet<MachineId> = sqlx::query_scalar(attached)
            .bind(id)
            .fetch_all(&mut *transaction)
            .await?
            .into_iter()
            .collect();

        if &attached != confirmed {
            return Err(Error::MachinesChanged);
        }

        sqlx::query(delete).bind(id).execute(&mut *transaction).await?;
        transaction.commit().await?;

        Ok(())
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
        let machine: &Machine = entity;

        let id = sqlx::query_scalar(
            "INSERT INTO machines (nickname, machine_model_id, environment_id, purchase_price, additional_parts, \
             nozzle_diameter, purchase_date, printed_time) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8) RETURNING id",
        )
        .bind(&machine.nickname)
        .bind(machine.machine_model_id)
        .bind(machine.environment_id)
        .bind(machine.purchase_price)
        .bind(machine.additional_parts)
        .bind(machine.nozzle_diameter)
        .bind(machine.purchase_date)
        .bind(machine.printed_time)
        .fetch_one(&self.pool)
        .await?;

        Ok(Record {
            id,
            data: machine.clone(),
        })
    }

    async fn update(&self, id: MachineId, patch: MachinePatch) -> Result<Record<Machine>, Error> {
        let query = "UPDATE machines SET \
                     nickname = $2, \
                     machine_model_id = $3, \
                     environment_id = $4, \
                     purchase_price = $5, \
                     additional_parts = $6, \
                     nozzle_diameter = $7, \
                     purchase_date = $8, \
                     printed_time = $9 \
                     WHERE id = $1";
        let mut transaction = self.pool.begin().await?;

        let record: Record<Machine> = sqlx::query_as("SELECT * FROM machines WHERE id = $1 FOR UPDATE")
            .bind(id)
            .fetch_optional(&mut *transaction)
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
            .execute(&mut *transaction)
            .await?;

        transaction.commit().await?;

        Ok(Record {
            id,
            data: validated.into_inner(),
        })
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
    fn machines_deserialize_only_when_valid_with_optional_fields_defaulting_to_none() {
        let machine: Machine = serde_json::from_str(
            r#"{"nickname": " Bambi ", "machine_model_id": 1, "environment_id": 2, "purchase_price": "549",
                "nozzle_diameter": "400", "purchase_date": "2025-03-14", "printed_time": "8000"}"#,
        )
        .unwrap();

        assert_eq!(machine.nickname.as_str(), "Bambi");
        assert_eq!(machine.environment_id, EnvironmentId(2));
        assert_eq!(machine.additional_parts, None);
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
        let kept: MachinePatch = serde_json::from_str(r#"{"printed_time": "12"}"#).unwrap();
        let cleared: MachinePatch = serde_json::from_str(r#"{"purchase_date": null}"#).unwrap();

        assert_eq!(
            kept,
            MachinePatch {
                printed_time: Some(NonNegative::new(Time::from_hours(12)).unwrap()),
                ..MachinePatch::default()
            }
        );
        assert_eq!(cleared.purchase_date, Some(None));
        assert!(serde_json::from_str::<MachinePatch>(r#"{"nozzle_diameter": "0"}"#).is_err());
        assert!(serde_json::from_str::<MachinePatch>(r#"{"machine_model_id": null}"#).is_err());
    }
}
