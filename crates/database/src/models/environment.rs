//! PostgreSQL storage for environments.

use acebau_core::{Environment, EnvironmentChangeset, EnvironmentId, NewEnvironment};

use crate::{Database, DatabaseError, Repository};

impl crate::Record for Environment {
    type Changeset = EnvironmentChangeset;
    type Id = EnvironmentId;
    type New = NewEnvironment;

    fn id(&self) -> EnvironmentId {
        self.id
    }
}

impl Repository<Environment> for Database {
    async fn fetch_all(&self) -> Result<Vec<Environment>, DatabaseError> {
        Ok(sqlx::query_as("SELECT * FROM environments ORDER BY name")
            .fetch_all(&self.pool)
            .await?)
    }

    async fn fetch_by_id(&self, id: EnvironmentId) -> Result<Environment, DatabaseError> {
        sqlx::query_as("SELECT * FROM environments WHERE id = $1")
            .bind(id)
            .fetch_optional(&self.pool)
            .await?
            .ok_or(DatabaseError::NotFound)
    }

    async fn insert(&self, new: &NewEnvironment) -> Result<Environment, DatabaseError> {
        let query = "INSERT INTO environments (name, electricity_price, utilization, fixed_costs, labour_rate) \
                     VALUES ($1, $2, $3, $4, $5) RETURNING *";

        Ok(sqlx::query_as(query)
            .bind(&new.name)
            .bind(new.electricity_price)
            .bind(new.utilization)
            .bind(new.fixed_costs)
            .bind(new.labour_rate)
            .fetch_one(&self.pool)
            .await?)
    }

    async fn update(&self, id: EnvironmentId, changeset: &EnvironmentChangeset) -> Result<Environment, DatabaseError> {
        let query = "UPDATE environments SET \
                     name = COALESCE($2, name), \
                     electricity_price = COALESCE($3, electricity_price), \
                     utilization = COALESCE($4, utilization), \
                     fixed_costs = COALESCE($5, fixed_costs), \
                     labour_rate = COALESCE($6, labour_rate) \
                     WHERE id = $1 RETURNING *";

        sqlx::query_as(query)
            .bind(id)
            .bind(&changeset.name)
            .bind(changeset.electricity_price)
            .bind(changeset.utilization)
            .bind(changeset.fixed_costs)
            .bind(changeset.labour_rate)
            .fetch_optional(&self.pool)
            .await?
            .ok_or(DatabaseError::NotFound)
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
