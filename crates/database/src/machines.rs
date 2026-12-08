//! The machines, each of a model and running in an environment.

use std::{
    collections::{BTreeSet, HashMap},
    num::NonZeroU32,
};

use acebau_machines::{Environment, Machine, MachineSetup, MachineState, Model};
use sqlx::{AssertSqlSafe, FromRow, PgConnection};

use crate::{Database, DatabaseError, Record, Repository};

/// Which machines to list: every one, or only those of a model, in an environment, or both.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::IntoParams), into_params(parameter_in = Query))]
pub struct MachineFilter {
    /// Only the machines of the model with this identifier.
    pub model: Option<i64>,
    /// Only the machines in the environment with this identifier.
    pub environment: Option<i64>,
}

/// The machines a deletion of their model or environment was confirmed with.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct ConfirmedMachines {
    /// The identifiers of every machine shown as deleted with it; empty when none was.
    pub machines: BTreeSet<i64>,
}

/// A machine as its table stores it, before its model and environment join it.
#[derive(FromRow)]
struct StoredMachine {
    #[sqlx(flatten)]
    record: Record<Machine>,
    state: MachineState,
    machines_in_environment: i64,
}

/// A kind of record machines belong to, which takes its machines with it when it is deleted.
pub trait MachineOwner {
    /// The table storing the records.
    const TABLE: &'static str;
    /// The column of `machines` referring to a record.
    const MACHINE_COLUMN: &'static str;
}

impl MachineOwner for Model {
    const TABLE: &'static str = "models";
    const MACHINE_COLUMN: &'static str = "model_id";
}

impl MachineOwner for Environment {
    const TABLE: &'static str = "environments";
    const MACHINE_COLUMN: &'static str = "environment_id";
}

impl Database {
    /// Deletes the record `id` of `T` for good with its machines, provided they are still exactly the `confirmed`
    /// ones. Fails with [`DatabaseError::NotFound`] when it does not exist, and with
    /// [`DatabaseError::AttachmentsChanged`], deleting nothing, when its machines differ from the confirmed ones.
    pub async fn delete_with_machines<T: MachineOwner>(
        &self,
        id: i64,
        confirmed: &ConfirmedMachines,
    ) -> Result<(), DatabaseError> {
        // The table and column names are constants, never input.
        let lock = format!("SELECT id FROM {} WHERE id = $1 FOR UPDATE", T::TABLE);
        let attached = format!("SELECT id FROM machines WHERE {} = $1", T::MACHINE_COLUMN);
        let delete = format!("DELETE FROM {} WHERE id = $1", T::TABLE);

        let mut transaction = self.pool.begin().await.map_err(DatabaseError::Query)?;

        // Locking the record keeps machines from joining it until the deletion ends.
        sqlx::query_scalar::<_, i64>(AssertSqlSafe(lock))
            .bind(id)
            .fetch_optional(&mut *transaction)
            .await
            .map_err(DatabaseError::Query)?
            .ok_or(DatabaseError::NotFound)?;

        let attached: BTreeSet<i64> = sqlx::query_scalar(AssertSqlSafe(attached))
            .bind(id)
            .fetch_all(&mut *transaction)
            .await
            .map_err(DatabaseError::Query)?
            .into_iter()
            .collect();

        if attached != confirmed.machines {
            return Err(DatabaseError::AttachmentsChanged);
        }

        sqlx::query(AssertSqlSafe(delete))
            .bind(id)
            .execute(&mut *transaction)
            .await
            .map_err(DatabaseError::Query)?;

        transaction.commit().await.map_err(DatabaseError::Query)
    }

    /// The machines `filter` keeps, ordered by nickname, with what their figures are calculated from, all read at the
    /// same moment.
    pub async fn fetch_machines(&self, filter: MachineFilter) -> Result<Vec<Record<MachineSetup>>, DatabaseError> {
        let mut transaction = self
            .pool
            .begin_with("BEGIN ISOLATION LEVEL REPEATABLE READ READ ONLY")
            .await
            .map_err(DatabaseError::Query)?;

        let machines = Self::fetch_setups(&mut transaction, filter, None).await?;

        transaction.commit().await.map_err(DatabaseError::Query)?;

        Ok(machines)
    }

    /// Changes the state of the machine `id`, and only its state. Fails with [`DatabaseError::NotFound`] when it does
    /// not exist.
    pub async fn update_machine_state(
        &self,
        id: i64,
        state: MachineState,
    ) -> Result<Record<MachineSetup>, DatabaseError> {
        let mut transaction = self.pool.begin().await.map_err(DatabaseError::Query)?;

        sqlx::query_scalar::<_, i64>("UPDATE machines SET state = $2 WHERE id = $1 RETURNING id")
            .bind(id)
            .bind(state)
            .fetch_optional(&mut *transaction)
            .await
            .map_err(DatabaseError::Query)?
            .ok_or(DatabaseError::NotFound)?;

        let machine = Self::fetch_setup(&mut transaction, id).await?;

        transaction.commit().await.map_err(DatabaseError::Query)?;

        Ok(machine)
    }

    /// The machine `id` with what its figures are calculated from. Fails with [`DatabaseError::NotFound`] when it does
    /// not exist.
    async fn fetch_setup(connection: &mut PgConnection, id: i64) -> Result<Record<MachineSetup>, DatabaseError> {
        Self::fetch_setups(connection, MachineFilter::default(), Some(id))
            .await?
            .pop()
            .ok_or(DatabaseError::NotFound)
    }

    /// The machines `filter` keeps, or only the machine `id`, ordered by nickname, each with its model, its
    /// environment and how many machines share that environment.
    async fn fetch_setups(
        connection: &mut PgConnection,
        filter: MachineFilter,
        id: Option<i64>,
    ) -> Result<Vec<Record<MachineSetup>>, DatabaseError> {
        let query = "SELECT machines.*, \
                     (SELECT count(*) FROM machines AS shared WHERE shared.environment_id = machines.environment_id) \
                     AS machines_in_environment \
                     FROM machines \
                     WHERE ($1::bigint IS NULL OR model_id = $1) AND ($2::bigint IS NULL OR environment_id = $2) \
                     AND ($3::bigint IS NULL OR id = $3) \
                     ORDER BY nickname";

        let stored: Vec<StoredMachine> = sqlx::query_as(query)
            .bind(filter.model)
            .bind(filter.environment)
            .bind(id)
            .fetch_all(&mut *connection)
            .await
            .map_err(DatabaseError::Query)?;

        let model_ids: Vec<_> = stored.iter().map(|machine| machine.record.data.model_id).collect();
        let environment_ids: Vec<_> = stored
            .iter()
            .map(|machine| machine.record.data.environment_id)
            .collect();

        let models: HashMap<i64, Model> = sqlx::query_as::<_, Record<Model>>("SELECT * FROM models WHERE id = ANY($1)")
            .bind(&model_ids)
            .fetch_all(&mut *connection)
            .await
            .map_err(DatabaseError::Query)?
            .into_iter()
            .map(|model| (model.id, model.data))
            .collect();

        let environments: HashMap<i64, Environment> =
            sqlx::query_as::<_, Record<Environment>>("SELECT * FROM environments WHERE id = ANY($1)")
                .bind(&environment_ids)
                .fetch_all(&mut *connection)
                .await
                .map_err(DatabaseError::Query)?
                .into_iter()
                .map(|environment| (environment.id, environment.data))
                .collect();

        stored
            .into_iter()
            .map(|stored| {
                let machine = stored.record.data;
                let missing = || DatabaseError::Query(sqlx::Error::RowNotFound);
                let machines_in_environment = u32::try_from(stored.machines_in_environment)
                    .ok()
                    .and_then(NonZeroU32::new)
                    .ok_or_else(missing)?;

                Ok(Record {
                    id: stored.record.id,
                    data: MachineSetup {
                        model: models.get(&machine.model_id).cloned().ok_or_else(missing)?,
                        environment: environments.get(&machine.environment_id).cloned().ok_or_else(missing)?,
                        state: stored.state,
                        machines_in_environment,
                        machine,
                    },
                })
            })
            .collect()
    }
}

/// Machines are ordered by nickname, which is unique, and their model and environment must exist. A new machine is
/// available; only [`Database::update_machine_state`] changes its state.
impl Repository<Machine, MachineSetup> for Database {
    async fn fetch_all(&self) -> Result<Vec<Record<MachineSetup>>, DatabaseError> {
        self.fetch_machines(MachineFilter::default()).await
    }

    async fn fetch_by_id(&self, id: i64) -> Result<Record<MachineSetup>, DatabaseError> {
        let mut transaction = self
            .pool
            .begin_with("BEGIN ISOLATION LEVEL REPEATABLE READ READ ONLY")
            .await
            .map_err(DatabaseError::Query)?;

        let machine = Self::fetch_setup(&mut transaction, id).await?;

        transaction.commit().await.map_err(DatabaseError::Query)?;

        Ok(machine)
    }

    async fn insert(&self, machine: &Machine) -> Result<Record<MachineSetup>, DatabaseError> {
        let query = "INSERT INTO machines (nickname, model_id, environment_id, purchase_price, additional_parts, \
                     nozzle_diameter, purchase_date, printed_time) \
                     VALUES ($1, $2, $3, $4, $5, $6, $7, $8) RETURNING id";

        let mut transaction = self.pool.begin().await.map_err(DatabaseError::Query)?;

        let id = sqlx::query_scalar::<_, i64>(query)
            .bind(machine.nickname.as_str())
            .bind(machine.model_id)
            .bind(machine.environment_id)
            .bind(machine.purchase_price.get())
            .bind(machine.additional_parts.get())
            .bind(machine.nozzle_diameter.get())
            .bind(machine.purchase_date)
            .bind(machine.printed_time.get())
            .fetch_one(&mut *transaction)
            .await
            .map_err(DatabaseError::from_write)?;

        let created = Self::fetch_setup(&mut transaction, id).await?;

        transaction.commit().await.map_err(DatabaseError::Query)?;

        Ok(created)
    }

    async fn update(&self, id: i64, machine: &Machine) -> Result<Record<MachineSetup>, DatabaseError> {
        let query = "UPDATE machines SET nickname = $2, model_id = $3, environment_id = $4, purchase_price = $5, \
                     additional_parts = $6, nozzle_diameter = $7, purchase_date = $8, printed_time = $9 \
                     WHERE id = $1 RETURNING id";

        let mut transaction = self.pool.begin().await.map_err(DatabaseError::Query)?;

        sqlx::query_scalar::<_, i64>(query)
            .bind(id)
            .bind(machine.nickname.as_str())
            .bind(machine.model_id)
            .bind(machine.environment_id)
            .bind(machine.purchase_price.get())
            .bind(machine.additional_parts.get())
            .bind(machine.nozzle_diameter.get())
            .bind(machine.purchase_date)
            .bind(machine.printed_time.get())
            .fetch_optional(&mut *transaction)
            .await
            .map_err(DatabaseError::from_write)?
            .ok_or(DatabaseError::NotFound)?;

        let updated = Self::fetch_setup(&mut transaction, id).await?;

        transaction.commit().await.map_err(DatabaseError::Query)?;

        Ok(updated)
    }

    async fn delete(&self, id: i64) -> Result<(), DatabaseError> {
        let result = sqlx::query("DELETE FROM machines WHERE id = $1")
            .bind(id)
            .execute(&self.pool)
            .await
            .map_err(DatabaseError::Query)?;

        if result.rows_affected() == 0 {
            return Err(DatabaseError::NotFound);
        }

        Ok(())
    }
}
