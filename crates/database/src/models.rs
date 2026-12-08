//! The printer models machines are bought as.

use acebau_machines::Model;

use crate::{Database, DatabaseError, Record, Repository};

/// Models are ordered by brand, then name, and a model's brand and name together are unique.
impl Repository<Model> for Database {
    async fn fetch_all(&self) -> Result<Vec<Record<Model>>, DatabaseError> {
        sqlx::query_as("SELECT * FROM models ORDER BY brand, name")
            .fetch_all(&self.pool)
            .await
            .map_err(DatabaseError::Query)
    }

    async fn fetch_by_id(&self, id: i64) -> Result<Record<Model>, DatabaseError> {
        sqlx::query_as("SELECT * FROM models WHERE id = $1")
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(DatabaseError::Query)?
            .ok_or(DatabaseError::NotFound)
    }

    async fn insert(&self, model: &Model) -> Result<Record<Model>, DatabaseError> {
        let query = "INSERT INTO models (brand, name, power, lifetime, maintenance) \
                     VALUES ($1, $2, $3, $4, $5) RETURNING *";

        sqlx::query_as(query)
            .bind(model.brand.as_str())
            .bind(model.name.as_str())
            .bind(model.power.get())
            .bind(model.lifetime.get())
            .bind(model.maintenance.get())
            .fetch_one(&self.pool)
            .await
            .map_err(DatabaseError::from_write)
    }

    async fn update(&self, id: i64, model: &Model) -> Result<Record<Model>, DatabaseError> {
        let query = "UPDATE models SET brand = $2, name = $3, power = $4, lifetime = $5, maintenance = $6 \
                     WHERE id = $1 RETURNING *";

        sqlx::query_as(query)
            .bind(id)
            .bind(model.brand.as_str())
            .bind(model.name.as_str())
            .bind(model.power.get())
            .bind(model.lifetime.get())
            .bind(model.maintenance.get())
            .fetch_optional(&self.pool)
            .await
            .map_err(DatabaseError::from_write)?
            .ok_or(DatabaseError::NotFound)
    }

    async fn delete(&self, id: i64) -> Result<(), DatabaseError> {
        let result = sqlx::query("DELETE FROM models WHERE id = $1")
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
