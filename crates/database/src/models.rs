//! The printer models machines are bought as.

use acebau_core::{Model, ModelChangeset, ModelId, NewModel};

use crate::{Database, DatabaseError, Repository};

/// Models are ordered by brand, then name; a brand and a name together are unique.
impl Repository<Model> for Database {
    async fn fetch_all(&self) -> Result<Vec<Model>, DatabaseError> {
        Ok(sqlx::query_as("SELECT * FROM models ORDER BY brand, name")
            .fetch_all(&self.pool)
            .await?)
    }

    async fn fetch_by_id(&self, id: ModelId) -> Result<Model, DatabaseError> {
        sqlx::query_as("SELECT * FROM models WHERE id = $1")
            .bind(id)
            .fetch_optional(&self.pool)
            .await?
            .ok_or(DatabaseError::NotFound)
    }

    async fn insert(&self, new: &NewModel) -> Result<Model, DatabaseError> {
        let query = "INSERT INTO models (brand, name, power, lifetime, maintenance) \
                     VALUES ($1, $2, $3, $4, $5) RETURNING *";

        Ok(sqlx::query_as(query)
            .bind(&new.brand)
            .bind(&new.name)
            .bind(new.power)
            .bind(new.lifetime)
            .bind(new.maintenance)
            .fetch_one(&self.pool)
            .await?)
    }

    async fn update(&self, id: ModelId, changeset: &ModelChangeset) -> Result<Model, DatabaseError> {
        let query = "UPDATE models SET \
                     brand = COALESCE($2, brand), \
                     name = COALESCE($3, name), \
                     power = COALESCE($4, power), \
                     lifetime = COALESCE($5, lifetime), \
                     maintenance = COALESCE($6, maintenance) \
                     WHERE id = $1 RETURNING *";

        sqlx::query_as(query)
            .bind(id)
            .bind(&changeset.brand)
            .bind(&changeset.name)
            .bind(changeset.power)
            .bind(changeset.lifetime)
            .bind(changeset.maintenance)
            .fetch_optional(&self.pool)
            .await?
            .ok_or(DatabaseError::NotFound)
    }

    async fn delete(&self, id: ModelId) -> Result<(), DatabaseError> {
        let result = sqlx::query("DELETE FROM models WHERE id = $1")
            .bind(id)
            .execute(&self.pool)
            .await?;

        if result.rows_affected() == 0 {
            return Err(DatabaseError::NotFound);
        }

        Ok(())
    }
}
