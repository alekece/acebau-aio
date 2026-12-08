//! The machines, each of a model and running in an environment.

use std::{
    collections::{BTreeSet, HashMap},
    num::NonZeroU32,
};

use acebau_core::{
    Environment, EnvironmentId, Machine, MachineChangeset, MachineId, MachineSetup, MachineState, Model, ModelId,
    NewMachine, Record,
};
use sqlx::{AssertSqlSafe, Encode, FromRow, PgConnection, Postgres, Type};

use crate::{Database, DatabaseError, Repository};

/// A kind of record machines belong to, which takes its machines with it when it is deleted.
pub trait MachineOwner: Record {
    /// The table storing the records.
    const TABLE: &'static str;
    /// The column of `machines` referring to a record.
    const MACHINE_COLUMN: &'static str;
}

impl MachineOwner for Model {
    const MACHINE_COLUMN: &'static str = "model_id";
    const TABLE: &'static str = "models";
}

impl MachineOwner for Environment {
    const MACHINE_COLUMN: &'static str = "environment_id";
    const TABLE: &'static str = "environments";
}

/// A machine as its table stores it, with how many machines share its environment.
#[derive(FromRow)]
struct SharedMachine {
    #[sqlx(flatten)]
    machine: Machine,
    machines_in_environment: i64,
}

impl Database {
    /// Deletes the record `id` of `T` for good with its machines, provided they are still exactly the `confirmed`
    /// ones. Fails with [`DatabaseError::NotFound`] when it does not exist, and with
    /// [`DatabaseError::AttachmentsChanged`], deleting nothing, when its machines differ from the confirmed ones.
    pub async fn delete_with_machines<T>(&self, id: T::Id, confirmed: &BTreeSet<MachineId>) -> Result<(), DatabaseError>
    where
        T: MachineOwner,
        T::Id: for<'q> Encode<'q, Postgres> + Type<Postgres> + Copy + Send,
    {
        // The table and column names are constants, never input.
        let lock = format!("SELECT 1 FROM {} WHERE id = $1 FOR UPDATE", T::TABLE);
        let attached = format!("SELECT id FROM machines WHERE {} = $1", T::MACHINE_COLUMN);
        let delete = format!("DELETE FROM {} WHERE id = $1", T::TABLE);

        let mut transaction = self.pool.begin().await?;

        // Locking the record keeps machines from joining it until the deletion ends.
        sqlx::query_scalar::<_, i32>(AssertSqlSafe(lock))
            .bind(id)
            .fetch_optional(&mut *transaction)
            .await?
            .ok_or(DatabaseError::NotFound)?;

        let attached: BTreeSet<MachineId> = sqlx::query_scalar(AssertSqlSafe(attached))
            .bind(id)
            .fetch_all(&mut *transaction)
            .await?
            .into_iter()
            .collect();

        if &attached != confirmed {
            return Err(DatabaseError::AttachmentsChanged);
        }

        sqlx::query(AssertSqlSafe(delete))
            .bind(id)
            .execute(&mut *transaction)
            .await?;

        Ok(transaction.commit().await?)
    }

    /// The machines of `model` and in `environment`, every one when both are `None`, ordered by nickname, with what
    /// their figures are calculated from, all read at the same moment.
    pub async fn fetch_machine_setups(
        &self,
        model: Option<ModelId>,
        environment: Option<EnvironmentId>,
    ) -> Result<Vec<MachineSetup>, DatabaseError> {
        let mut transaction = self
            .pool
            .begin_with("BEGIN ISOLATION LEVEL REPEATABLE READ READ ONLY")
            .await?;

        let setups = Self::fetch_setups(&mut transaction, model, environment, None).await?;

        transaction.commit().await?;

        Ok(setups)
    }

    /// The machine `id` with what its figures are calculated from, all read at the same moment. Fails with
    /// [`DatabaseError::NotFound`] when it does not exist.
    pub async fn fetch_machine_setup(&self, id: MachineId) -> Result<MachineSetup, DatabaseError> {
        let mut transaction = self
            .pool
            .begin_with("BEGIN ISOLATION LEVEL REPEATABLE READ READ ONLY")
            .await?;

        let setup = Self::fetch_setups(&mut transaction, None, None, Some(id))
            .await?
            .pop()
            .ok_or(DatabaseError::NotFound)?;

        transaction.commit().await?;

        Ok(setup)
    }

    /// Changes the state of the machine `id`, and only its state. Fails with [`DatabaseError::NotFound`] when it does
    /// not exist.
    pub async fn update_machine_state(&self, id: MachineId, state: MachineState) -> Result<Machine, DatabaseError> {
        sqlx::query_as("UPDATE machines SET state = $2 WHERE id = $1 RETURNING *")
            .bind(id)
            .bind(state)
            .fetch_optional(&self.pool)
            .await?
            .ok_or(DatabaseError::NotFound)
    }

    /// The machines of `model`, in `environment` and with the identifier `id`, each filter applying only when set,
    /// ordered by nickname, each with its model, its environment and how many machines share that environment.
    async fn fetch_setups(
        connection: &mut PgConnection,
        model: Option<ModelId>,
        environment: Option<EnvironmentId>,
        id: Option<MachineId>,
    ) -> Result<Vec<MachineSetup>, DatabaseError> {
        let query = "SELECT machines.*, \
                     (SELECT count(*) FROM machines AS shared WHERE shared.environment_id = machines.environment_id) \
                     AS machines_in_environment \
                     FROM machines \
                     WHERE ($1::bigint IS NULL OR model_id = $1) AND ($2::bigint IS NULL OR environment_id = $2) \
                     AND ($3::bigint IS NULL OR id = $3) \
                     ORDER BY nickname";

        let machines: Vec<SharedMachine> = sqlx::query_as(query)
            .bind(model)
            .bind(environment)
            .bind(id)
            .fetch_all(&mut *connection)
            .await?;

        let model_ids: Vec<i64> = machines.iter().map(|shared| shared.machine.model_id.0).collect();
        let environment_ids: Vec<i64> = machines.iter().map(|shared| shared.machine.environment_id.0).collect();

        let models: HashMap<ModelId, Model> = sqlx::query_as::<_, Model>("SELECT * FROM models WHERE id = ANY($1)")
            .bind(&model_ids)
            .fetch_all(&mut *connection)
            .await?
            .into_iter()
            .map(|model| (model.id, model))
            .collect();

        let environments: HashMap<EnvironmentId, Environment> =
            sqlx::query_as::<_, Environment>("SELECT * FROM environments WHERE id = ANY($1)")
                .bind(&environment_ids)
                .fetch_all(&mut *connection)
                .await?
                .into_iter()
                .map(|environment| (environment.id, environment))
                .collect();

        machines
            .into_iter()
            .map(|shared| {
                // The foreign keys and the count, read in the same snapshot, keep each of these present.
                let missing = || DatabaseError::Query(sqlx::Error::RowNotFound);
                let machine = shared.machine;

                Ok(MachineSetup {
                    model: models.get(&machine.model_id).cloned().ok_or_else(missing)?,
                    environment: environments.get(&machine.environment_id).cloned().ok_or_else(missing)?,
                    machines_in_environment: u32::try_from(shared.machines_in_environment)
                        .ok()
                        .and_then(NonZeroU32::new)
                        .ok_or_else(missing)?,
                    machine,
                })
            })
            .collect()
    }
}

/// Machines are ordered by nickname, which is unique, and their model and environment must exist. A new machine is
/// available; only [`Database::update_machine_state`] changes its state.
impl Repository<Machine> for Database {
    async fn fetch_all(&self) -> Result<Vec<Machine>, DatabaseError> {
        Ok(sqlx::query_as("SELECT * FROM machines ORDER BY nickname")
            .fetch_all(&self.pool)
            .await?)
    }

    async fn fetch_by_id(&self, id: MachineId) -> Result<Machine, DatabaseError> {
        sqlx::query_as("SELECT * FROM machines WHERE id = $1")
            .bind(id)
            .fetch_optional(&self.pool)
            .await?
            .ok_or(DatabaseError::NotFound)
    }

    async fn insert(&self, new: &NewMachine) -> Result<Machine, DatabaseError> {
        let query = "INSERT INTO machines (nickname, model_id, environment_id, purchase_price, additional_parts, \
                     nozzle_diameter, purchase_date, printed_time) \
                     VALUES ($1, $2, $3, $4, $5, $6, $7, $8) RETURNING *";

        Ok(sqlx::query_as(query)
            .bind(&new.nickname)
            .bind(new.model_id)
            .bind(new.environment_id)
            .bind(new.purchase_price)
            .bind(new.additional_parts)
            .bind(new.nozzle_diameter)
            .bind(new.purchase_date)
            .bind(new.printed_time)
            .fetch_one(&self.pool)
            .await?)
    }

    async fn update(&self, id: MachineId, changeset: &MachineChangeset) -> Result<Machine, DatabaseError> {
        // The purchase date may be cleared: `$8` tells whether the changeset holds it, `$9` its new value.
        let query = "UPDATE machines SET \
                     nickname = COALESCE($2, nickname), \
                     model_id = COALESCE($3, model_id), \
                     environment_id = COALESCE($4, environment_id), \
                     purchase_price = COALESCE($5, purchase_price), \
                     additional_parts = COALESCE($6, additional_parts), \
                     nozzle_diameter = COALESCE($7, nozzle_diameter), \
                     purchase_date = CASE WHEN $8 THEN $9 ELSE purchase_date END, \
                     printed_time = COALESCE($10, printed_time) \
                     WHERE id = $1 RETURNING *";

        sqlx::query_as(query)
            .bind(id)
            .bind(&changeset.nickname)
            .bind(changeset.model_id)
            .bind(changeset.environment_id)
            .bind(changeset.purchase_price)
            .bind(changeset.additional_parts)
            .bind(changeset.nozzle_diameter)
            .bind(changeset.purchase_date.is_some())
            .bind(changeset.purchase_date.flatten())
            .bind(changeset.printed_time)
            .fetch_optional(&self.pool)
            .await?
            .ok_or(DatabaseError::NotFound)
    }

    async fn delete(&self, id: MachineId) -> Result<(), DatabaseError> {
        let result = sqlx::query("DELETE FROM machines WHERE id = $1")
            .bind(id)
            .execute(&self.pool)
            .await?;

        if result.rows_affected() == 0 {
            return Err(DatabaseError::NotFound);
        }

        Ok(())
    }
}
