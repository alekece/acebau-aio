//! The environments machines run in.

use acebau_machines::{Environment, EnvironmentFields};
use acebau_unit::{Decimal, Fraction, PricePerEnergy, PricePerHour, PricePerYear};
use sqlx::FromRow;

use crate::{Database, DatabaseError};

#[derive(FromRow)]
struct EnvironmentRow {
    id: i64,
    name: String,
    electricity_price: Decimal,
    utilization: Decimal,
    fixed_costs: Decimal,
    labour_rate: Decimal,
}

impl TryFrom<EnvironmentRow> for Environment {
    type Error = DatabaseError;

    fn try_from(row: EnvironmentRow) -> Result<Self, Self::Error> {
        let fields = EnvironmentFields::new(
            &row.name,
            PricePerEnergy::new(row.electricity_price),
            Fraction::new(row.utilization),
            PricePerYear::new(row.fixed_costs),
            PricePerHour::new(row.labour_rate),
        )
        .map_err(|error| DatabaseError::InvalidRecord(error.into()))?;

        Ok(Self { id: row.id, fields })
    }
}

impl Database {
    /// Every environment, ordered by name.
    pub async fn environments(&self) -> Result<Vec<Environment>, DatabaseError> {
        sqlx::query_as::<_, EnvironmentRow>(
            "SELECT id, name, electricity_price, utilization, fixed_costs, labour_rate FROM environments ORDER BY name",
        )
        .fetch_all(&self.pool)
        .await
        .map_err(DatabaseError::Query)?
        .into_iter()
        .map(Environment::try_from)
        .collect()
    }

    /// The environment `id`, if it exists.
    pub async fn environment(&self, id: i64) -> Result<Option<Environment>, DatabaseError> {
        sqlx::query_as::<_, EnvironmentRow>(
            "SELECT id, name, electricity_price, utilization, fixed_costs, labour_rate FROM environments WHERE id = $1",
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(DatabaseError::Query)?
        .map(Environment::try_from)
        .transpose()
    }

    /// Stores a new environment. Fails with [`DatabaseError::NameTaken`] when another one has its name.
    pub async fn create_environment(&self, fields: &EnvironmentFields) -> Result<Environment, DatabaseError> {
        let query = "INSERT INTO environments (name, electricity_price, utilization, fixed_costs, labour_rate) \
                     VALUES ($1, $2, $3, $4, $5) \
                     RETURNING id, name, electricity_price, utilization, fixed_costs, labour_rate";

        sqlx::query_as::<_, EnvironmentRow>(query)
            .bind(fields.name())
            .bind(fields.electricity_price().value())
            .bind(fields.utilization().value())
            .bind(fields.fixed_costs().value())
            .bind(fields.labour_rate().value())
            .fetch_one(&self.pool)
            .await
            .map_err(DatabaseError::from_write)?
            .try_into()
    }

    /// Replaces every field of the environment `id`, if it exists. Fails with [`DatabaseError::NameTaken`] when
    /// another one has the new name.
    pub async fn replace_environment(
        &self,
        id: i64,
        fields: &EnvironmentFields,
    ) -> Result<Option<Environment>, DatabaseError> {
        let query = "UPDATE environments \
                     SET name = $2, electricity_price = $3, utilization = $4, fixed_costs = $5, labour_rate = $6 \
                     WHERE id = $1 \
                     RETURNING id, name, electricity_price, utilization, fixed_costs, labour_rate";

        sqlx::query_as::<_, EnvironmentRow>(query)
            .bind(id)
            .bind(fields.name())
            .bind(fields.electricity_price().value())
            .bind(fields.utilization().value())
            .bind(fields.fixed_costs().value())
            .bind(fields.labour_rate().value())
            .fetch_optional(&self.pool)
            .await
            .map_err(DatabaseError::from_write)?
            .map(Environment::try_from)
            .transpose()
    }

    /// Deletes the environment `id` for good. Returns whether it existed.
    pub async fn delete_environment(&self, id: i64) -> Result<bool, DatabaseError> {
        let result = sqlx::query("DELETE FROM environments WHERE id = $1")
            .bind(id)
            .execute(&self.pool)
            .await
            .map_err(DatabaseError::Query)?;

        Ok(result.rows_affected() > 0)
    }
}
