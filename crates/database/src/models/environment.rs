//! PostgreSQL storage for environments.

use acebau_core::{Apply, Entity, Environment, EnvironmentId, EnvironmentPatch, Record, Validated};
use sqlx::FromRow;

use crate::{Database, DatabaseError, Repository};

#[derive(FromRow)]
struct EnvironmentRow {
    id: EnvironmentId,
    #[sqlx(flatten)]
    data: Environment,
}

impl EnvironmentRow {
    fn into_record(mut self) -> Result<Record<Environment>, DatabaseError> {
        if self
            .data
            .fixed_costs
            .is_some_and(|cost| cost.get() == Default::default())
        {
            self.data.fixed_costs = None;
        }

        let data = self.data.validate().map_err(DatabaseError::Invalid)?.into_inner();

        Ok(Record { id: self.id, data })
    }
}

impl Repository<Environment> for Database {
    async fn fetch_all(&self) -> Result<Vec<Record<Environment>>, DatabaseError> {
        sqlx::query_as::<_, EnvironmentRow>("SELECT * FROM environments ORDER BY name")
            .fetch_all(&self.pool)
            .await?
            .into_iter()
            .map(EnvironmentRow::into_record)
            .collect()
    }

    async fn fetch_by_id(&self, id: EnvironmentId) -> Result<Record<Environment>, DatabaseError> {
        sqlx::query_as::<_, EnvironmentRow>("SELECT * FROM environments WHERE id = $1")
            .bind(id)
            .fetch_optional(&self.pool)
            .await?
            .ok_or(DatabaseError::NotFound)?
            .into_record()
    }

    async fn insert(&self, entity: &Validated<Environment>) -> Result<Record<Environment>, DatabaseError> {
        let environment = entity.get();
        let id = sqlx::query_scalar(
            "INSERT INTO environments (name, electricity_price, utilization, fixed_costs, labour_rate) \
             VALUES ($1, $2, $3, $4, $5) RETURNING id",
        )
        .bind(&environment.name)
        .bind(environment.electricity_price)
        .bind(environment.utilization)
        .bind(environment.fixed_costs.unwrap_or_default())
        .bind(environment.labour_rate)
        .fetch_one(&self.pool)
        .await?;

        Ok(Record {
            id,
            data: environment.clone(),
        })
    }

    async fn update(&self, id: EnvironmentId, patch: EnvironmentPatch) -> Result<Record<Environment>, DatabaseError> {
        let query = "UPDATE environments SET \
                     name = $2, \
                     electricity_price = $3, \
                     utilization = $4, \
                     fixed_costs = $5, \
                     labour_rate = $6 \
                     WHERE id = $1";
        let mut transaction = self.pool.begin().await?;

        let record = sqlx::query_as::<_, EnvironmentRow>("SELECT * FROM environments WHERE id = $1 FOR UPDATE")
            .bind(id)
            .fetch_optional(&mut *transaction)
            .await?
            .ok_or(DatabaseError::NotFound)?
            .into_record()?;
        let validated = patch.apply(record.data).validate().map_err(DatabaseError::Invalid)?;
        let environment = validated.get();

        sqlx::query(query)
            .bind(id)
            .bind(&environment.name)
            .bind(environment.electricity_price)
            .bind(environment.utilization)
            .bind(environment.fixed_costs.unwrap_or_default())
            .bind(environment.labour_rate)
            .execute(&mut *transaction)
            .await?;

        transaction.commit().await?;

        Ok(Record {
            id,
            data: validated.into_inner(),
        })
    }

    async fn delete(&self, id: EnvironmentId) -> Result<(), DatabaseError> {
        let result = sqlx::query("DELETE FROM environments WHERE id = $1")
            .bind(id)
            .execute(&self.pool)
            .await?;

        if result.rows_affected() == 0 {
            return Err(DatabaseError::NotFound);
        }

        Ok(())
    }
}
