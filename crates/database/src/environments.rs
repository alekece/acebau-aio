//! The environments machines run in.

use acebau_machines::Environment;

use crate::{Database, DatabaseError, Record, Repository};

impl Repository<Environment> for Database {
    async fn fetch_all(&self) -> Result<Vec<Record<Environment>>, DatabaseError> {
        sqlx::query_as("SELECT * FROM environments ORDER BY name")
            .fetch_all(&self.pool)
            .await
            .map_err(DatabaseError::Query)
    }

    async fn fetch_by_id(&self, id: i64) -> Result<Record<Environment>, DatabaseError> {
        sqlx::query_as("SELECT * FROM environments WHERE id = $1")
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(DatabaseError::Query)?
            .ok_or(DatabaseError::NotFound)
    }

    async fn insert(&self, environment: &Environment) -> Result<Record<Environment>, DatabaseError> {
        let query = "INSERT INTO environments (name, electricity_price, utilization, fixed_costs, labour_rate) \
                     VALUES ($1, $2, $3, $4, $5) RETURNING *";

        sqlx::query_as(query)
            .bind(environment.name.as_str())
            .bind(environment.electricity_price.get())
            .bind(environment.utilization.get())
            .bind(environment.fixed_costs.get())
            .bind(environment.labour_rate.get())
            .fetch_one(&self.pool)
            .await
            .map_err(DatabaseError::from_write)
    }

    async fn update(&self, id: i64, environment: &Environment) -> Result<Record<Environment>, DatabaseError> {
        let query = "UPDATE environments \
                     SET name = $2, electricity_price = $3, utilization = $4, fixed_costs = $5, labour_rate = $6 \
                     WHERE id = $1 RETURNING *";

        sqlx::query_as(query)
            .bind(id)
            .bind(environment.name.as_str())
            .bind(environment.electricity_price.get())
            .bind(environment.utilization.get())
            .bind(environment.fixed_costs.get())
            .bind(environment.labour_rate.get())
            .fetch_optional(&self.pool)
            .await
            .map_err(DatabaseError::from_write)?
            .ok_or(DatabaseError::NotFound)
    }

    async fn delete(&self, id: i64) -> Result<(), DatabaseError> {
        let result = sqlx::query("DELETE FROM environments WHERE id = $1")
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
