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
    fn into_record(self) -> Result<Record<Environment>, DatabaseError> {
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
        .bind(environment.fixed_costs)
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
                     name = CASE WHEN $2 THEN $3 ELSE name END, \
                     electricity_price = CASE WHEN $4 THEN $5 ELSE electricity_price END, \
                     utilization = CASE WHEN $6 THEN $7 ELSE utilization END, \
                     fixed_costs = CASE WHEN $8 THEN $9 ELSE fixed_costs END, \
                     labour_rate = CASE WHEN $10 THEN $11 ELSE labour_rate END \
                     WHERE id = $1";
        let mut transaction = self.pool.begin().await?;

        let record = sqlx::query_as::<_, EnvironmentRow>("SELECT * FROM environments WHERE id = $1 FOR UPDATE")
            .bind(id)
            .fetch_optional(&mut *transaction)
            .await?
            .ok_or(DatabaseError::NotFound)?
            .into_record()?;
        let changes_name = patch.name.is_some();
        let changes_electricity_price = patch.electricity_price.is_some();
        let changes_utilization = patch.utilization.is_some();
        let changes_fixed_costs = patch.fixed_costs.is_some();
        let changes_labour_rate = patch.labour_rate.is_some();
        let validated = patch.apply(record.data).validate().map_err(DatabaseError::Invalid)?;
        let environment = validated.get();

        sqlx::query(query)
            .bind(id)
            .bind(changes_name)
            .bind(&environment.name)
            .bind(changes_electricity_price)
            .bind(environment.electricity_price)
            .bind(changes_utilization)
            .bind(environment.utilization)
            .bind(changes_fixed_costs)
            .bind(environment.fixed_costs)
            .bind(changes_labour_rate)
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
