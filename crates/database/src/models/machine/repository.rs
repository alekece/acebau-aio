//! The PostgreSQL storage of machines.

use std::future::Future;

use sqlx::{PgConnection, Postgres, postgres::PgArguments};

use super::{ExpandedMachine, Machine, MachineFilter, MachineId, MachinePatch};
use crate::{Apply, Database, Entity, Error, Record, Repository, Validated};

/// The machine operations beyond the generic ones, each answering machines expanded with what their figures need.
pub trait MachineRepository: Repository<Machine> {
    /// The machines `filter` keeps, ordered by nickname.
    fn find_machines(&self, filter: MachineFilter) -> impl Future<Output = Result<Vec<ExpandedMachine>, Error>> + Send;

    /// The machine `id`. Fails with [`Error::NotFound`] when it does not exist.
    fn get_machine(&self, id: MachineId) -> impl Future<Output = Result<ExpandedMachine, Error>> + Send;

    /// Stores a new machine and answers it, read in the same transaction: it is stored only when its answer can be
    /// read. Fails as [`Repository::insert`] does.
    fn create_machine(
        &self,
        entity: &Validated<Machine>,
    ) -> impl Future<Output = Result<ExpandedMachine, Error>> + Send;

    /// Patches the machine `id` and answers it, read in the same transaction: it changes only when its answer can be
    /// read. Fails as [`Repository::update`] does.
    fn update_machine(
        &self,
        id: MachineId,
        patch: MachinePatch,
    ) -> impl Future<Output = Result<ExpandedMachine, Error>> + Send;

    /// The query reading the machines `filter` keeps, or only the machine `id` when set, expanded.
    fn expanded_machines(
        filter: MachineFilter,
        id: Option<MachineId>,
    ) -> sqlx::query::QueryAs<'static, Postgres, ExpandedMachine, PgArguments>;

    /// Stores a new machine on `connection`, so a caller can read it in the same transaction.
    fn insert_machine_in(
        connection: &mut PgConnection,
        entity: &Validated<Machine>,
    ) -> impl Future<Output = Result<Record<Machine>, Error>> + Send;

    /// Patches the machine `id` on `connection`, so a caller can read it in the same transaction.
    fn update_machine_in(
        connection: &mut PgConnection,
        id: MachineId,
        patch: MachinePatch,
    ) -> impl Future<Output = Result<Record<Machine>, Error>> + Send;
}

impl MachineRepository for Database {
    async fn find_machines(&self, filter: MachineFilter) -> Result<Vec<ExpandedMachine>, Error> {
        Ok(Self::expanded_machines(filter, None).fetch_all(&self.pool).await?)
    }

    async fn get_machine(&self, id: MachineId) -> Result<ExpandedMachine, Error> {
        Self::expanded_machines(MachineFilter::default(), Some(id))
            .fetch_optional(&self.pool)
            .await?
            .ok_or(Error::NotFound)
    }

    async fn create_machine(&self, entity: &Validated<Machine>) -> Result<ExpandedMachine, Error> {
        let mut transaction = self.pool.begin().await?;
        let record = Self::insert_machine_in(&mut transaction, entity).await?;

        let machine = Self::expanded_machines(MachineFilter::default(), Some(record.id))
            .fetch_one(&mut *transaction)
            .await?;

        transaction.commit().await?;

        Ok(machine)
    }

    async fn update_machine(&self, id: MachineId, patch: MachinePatch) -> Result<ExpandedMachine, Error> {
        let mut transaction = self.pool.begin().await?;

        Self::update_machine_in(&mut transaction, id, patch).await?;

        let machine = Self::expanded_machines(MachineFilter::default(), Some(id))
            .fetch_one(&mut *transaction)
            .await?;

        transaction.commit().await?;

        Ok(machine)
    }

    fn expanded_machines(
        filter: MachineFilter,
        id: Option<MachineId>,
    ) -> sqlx::query::QueryAs<'static, Postgres, ExpandedMachine, PgArguments> {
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
