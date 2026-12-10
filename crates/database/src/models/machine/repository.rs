//! The PostgreSQL storage of machines.

use sqlx::{Postgres, postgres::PgArguments, query::QueryAs};

use super::{ExpandedMachine, Machine, MachineFilter, MachineId, MachinePatch};
use crate::{Apply, Entity, Error, Executor, ReadOnlyRepository, Record, Repository, Validated};

impl<D: Executor> ReadOnlyRepository<Record<Machine>> for D {
    type Filter = MachineFilter;
    type Id = MachineId;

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
}

impl<D: Executor> ReadOnlyRepository<ExpandedMachine> for D {
    type Filter = MachineFilter;
    type Id = MachineId;

    async fn find(&mut self, filter: MachineFilter) -> Result<Vec<ExpandedMachine>, Error> {
        Ok(ExpandedMachine::query(filter, None).fetch_all(self.executor()).await?)
    }

    async fn fetch_by_id(&mut self, id: MachineId) -> Result<ExpandedMachine, Error> {
        ExpandedMachine::query(MachineFilter::default(), Some(id))
            .fetch_optional(self.executor())
            .await?
            .ok_or(Error::NotFound)
    }
}

impl<D: Executor> Repository<Machine> for D {
    async fn insert(&mut self, entity: &Validated<Machine>) -> Result<Record<Machine>, Error> {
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
        .fetch_one(self.executor())
        .await?;

        Ok(Record {
            id,
            data: machine.clone(),
        })
    }

    async fn update(&mut self, id: MachineId, patch: MachinePatch) -> Result<Record<Machine>, Error> {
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
        let mut transaction = self.begin().await?;

        let record: Record<Machine> = sqlx::query_as("SELECT * FROM machines WHERE id = $1 FOR UPDATE")
            .bind(id)
            .fetch_optional(transaction.executor())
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
            .execute(transaction.executor())
            .await?;

        transaction.commit().await?;

        Ok(Record {
            id,
            data: validated.into_inner(),
        })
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

impl ExpandedMachine {
    /// The query reading the machines `filter` keeps, or only the machine `id` when set, expanded.
    fn query(filter: MachineFilter, id: Option<MachineId>) -> QueryAs<'static, Postgres, Self, PgArguments> {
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
}
