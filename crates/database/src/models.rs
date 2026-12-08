//! The printer models machines are bought as.

use acebau_machines::{Model, ModelFields};
use acebau_unit::{Decimal, Power, PricePerYear, Time};
use sqlx::FromRow;

use crate::{Database, DatabaseError};

#[derive(FromRow)]
struct ModelRow {
    id: i64,
    brand: String,
    name: String,
    power: Decimal,
    lifetime: Decimal,
    maintenance: Decimal,
}

impl TryFrom<ModelRow> for Model {
    type Error = DatabaseError;

    fn try_from(row: ModelRow) -> Result<Self, Self::Error> {
        let fields = ModelFields::new(
            &row.brand,
            &row.name,
            Power::new(row.power),
            Time::new(row.lifetime),
            PricePerYear::new(row.maintenance),
        )
        .map_err(|error| DatabaseError::InvalidRecord(error.into()))?;

        Ok(Self { id: row.id, fields })
    }
}

impl Database {
    /// Every model, ordered by brand then name.
    pub async fn models(&self) -> Result<Vec<Model>, DatabaseError> {
        sqlx::query_as::<_, ModelRow>(
            "SELECT id, brand, name, power, lifetime, maintenance FROM models ORDER BY brand, name",
        )
        .fetch_all(&self.pool)
        .await
        .map_err(DatabaseError::Query)?
        .into_iter()
        .map(Model::try_from)
        .collect()
    }

    /// The model `id`, if it exists.
    pub async fn model(&self, id: i64) -> Result<Option<Model>, DatabaseError> {
        sqlx::query_as::<_, ModelRow>("SELECT id, brand, name, power, lifetime, maintenance FROM models WHERE id = $1")
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(DatabaseError::Query)?
            .map(Model::try_from)
            .transpose()
    }

    /// Stores a new model. Fails with [`DatabaseError::NameTaken`] when another one has its brand and name.
    pub async fn create_model(&self, fields: &ModelFields) -> Result<Model, DatabaseError> {
        let query = "INSERT INTO models (brand, name, power, lifetime, maintenance) \
                     VALUES ($1, $2, $3, $4, $5) \
                     RETURNING id, brand, name, power, lifetime, maintenance";

        sqlx::query_as::<_, ModelRow>(query)
            .bind(fields.brand())
            .bind(fields.name())
            .bind(fields.power().value())
            .bind(fields.lifetime().value())
            .bind(fields.maintenance().value())
            .fetch_one(&self.pool)
            .await
            .map_err(DatabaseError::from_write)?
            .try_into()
    }

    /// Replaces every field of the model `id`, if it exists. Fails with [`DatabaseError::NameTaken`] when another
    /// one has the new brand and name.
    pub async fn replace_model(&self, id: i64, fields: &ModelFields) -> Result<Option<Model>, DatabaseError> {
        let query = "UPDATE models \
                     SET brand = $2, name = $3, power = $4, lifetime = $5, maintenance = $6 \
                     WHERE id = $1 \
                     RETURNING id, brand, name, power, lifetime, maintenance";

        sqlx::query_as::<_, ModelRow>(query)
            .bind(id)
            .bind(fields.brand())
            .bind(fields.name())
            .bind(fields.power().value())
            .bind(fields.lifetime().value())
            .bind(fields.maintenance().value())
            .fetch_optional(&self.pool)
            .await
            .map_err(DatabaseError::from_write)?
            .map(Model::try_from)
            .transpose()
    }

    /// Deletes the model `id` for good. Returns whether it existed.
    pub async fn delete_model(&self, id: i64) -> Result<bool, DatabaseError> {
        let result = sqlx::query("DELETE FROM models WHERE id = $1")
            .bind(id)
            .execute(&self.pool)
            .await
            .map_err(DatabaseError::Query)?;

        Ok(result.rows_affected() > 0)
    }
}
