//! Environments and their PostgreSQL storage.

use acebau_unit::{Fraction, PricePerEnergy, PricePerPeriod, PricePerTime};
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use struct_patch::Patch;

use crate::{
    Database, DatabaseError, Repository,
    models::{Apply, Entity, Record, Validated},
    types::{NonBlank, NonNegative, Percentage, ValueError},
};

/// The identifier of an environment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, sqlx::Type)]
#[sqlx(transparent)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(transparent))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct EnvironmentId(pub i64);

/// A place machines run in, such as the home workshop. Prices exclude VAT.
#[derive(Debug, Clone, PartialEq, Eq, Patch, sqlx::FromRow)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
#[patch(attribute(cfg_attr(
    feature = "serde",
    serde_with::apply(
        Option<Option<_>> => #[serde(default, with = "::serde_with::rust::double_option")],
        Option<NonBlank> => #[serde(default, deserialize_with = "crate::types::deserialize_present")],
        Option<NonNegative<_>> => #[serde(default, deserialize_with = "crate::types::deserialize_present")],
        Option<Percentage> => #[serde(default, deserialize_with = "crate::types::deserialize_present")],
    )
)))]
#[patch(attribute(cfg_attr(
    feature = "utoipa",
    serde_with::apply(
        Option<Option<_>> => #[schema(nullable = true)],
        Option<NonBlank> => #[schema(nullable = false)],
        Option<NonNegative<_>> => #[schema(nullable = false)],
        Option<Percentage> => #[schema(nullable = false)] #[doc = "The share of time its machines are expected to print, above 0 and at most 1."],
    )
)))]
#[patch(attribute(derive(Debug, Default, PartialEq)))]
#[patch(attribute(cfg_attr(feature = "serde", derive(Deserialize))))]
#[patch(attribute(cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))))]
pub struct Environment {
    /// Unique among environments.
    pub name: NonBlank,
    /// What electricity costs there, at least 0.
    pub electricity_price: NonNegative<PricePerEnergy>,
    /// The share of time its machines are expected to print, above 0 and at most 1.
    pub usage: Percentage,
    /// Costs of the place, such as rent, shared across its machines' printing hours, at least 0.
    #[cfg_attr(feature = "serde", serde(default))]
    pub fixed_costs: Option<NonNegative<PricePerPeriod>>,
    /// What an hour of work costs for the people who work there, at least 0.
    pub labour_rate: NonNegative<PricePerTime>,
}

impl Entity for Environment {
    type Id = EnvironmentId;
    type Patch = EnvironmentPatch;

    /// Rejects a usage of 0: machines that never print have no hourly cost.
    fn validate(self) -> Result<Validated<Self>, ValueError> {
        if self.usage.get() == Fraction::default() {
            return Err(ValueError::OutOfRange);
        }

        Ok(Validated::new(self))
    }
}

impl Repository<Environment> for Database {
    async fn fetch_all(&self) -> Result<Vec<Record<Environment>>, DatabaseError> {
        let records = sqlx::query_as("SELECT * FROM environments ORDER BY name")
            .fetch_all(&self.pool)
            .await?;

        Ok(records)
    }

    async fn fetch_by_id(&self, id: EnvironmentId) -> Result<Record<Environment>, DatabaseError> {
        sqlx::query_as("SELECT * FROM environments WHERE id = $1")
            .bind(id)
            .fetch_optional(&self.pool)
            .await?
            .ok_or(DatabaseError::NotFound)
    }

    async fn insert(&self, entity: &Validated<Environment>) -> Result<Record<Environment>, DatabaseError> {
        let environment = entity.get();

        let id = sqlx::query_scalar(
            "INSERT INTO environments (name, electricity_price, usage, fixed_costs, labour_rate) \
             VALUES ($1, $2, $3, $4, $5) RETURNING id",
        )
        .bind(&environment.name)
        .bind(environment.electricity_price)
        .bind(environment.usage)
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
                     name = $2, \
                     electricity_price = $3, \
                     usage = $4, \
                     fixed_costs = $5, \
                     labour_rate = $6 \
                     WHERE id = $1";
        let mut transaction = self.pool.begin().await?;

        let record: Record<Environment> = sqlx::query_as("SELECT * FROM environments WHERE id = $1 FOR UPDATE")
            .bind(id)
            .fetch_optional(&mut *transaction)
            .await?
            .ok_or(DatabaseError::NotFound)?;

        let validated = patch.apply(record.data).validate().map_err(DatabaseError::Invalid)?;
        let environment = validated.get();

        sqlx::query(query)
            .bind(id)
            .bind(&environment.name)
            .bind(environment.electricity_price)
            .bind(environment.usage)
            .bind(environment.fixed_costs)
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

#[cfg(test)]
mod tests {
    use acebau_unit::Decimal;
    use rust_decimal::dec;

    use super::*;

    fn environment(usage: Decimal) -> Environment {
        Environment {
            name: NonBlank::new("Local").unwrap(),
            electricity_price: NonNegative::new(PricePerEnergy::new(dec!(0.2016))).unwrap(),
            usage: Percentage::new(Fraction::new(usage)).unwrap(),
            fixed_costs: None,
            labour_rate: NonNegative::new(PricePerTime::new(20)).unwrap(),
        }
    }

    #[test]
    fn environments_are_valid_only_with_a_usage_above_0() {
        assert!(environment(dec!(0.001)).validate().is_ok());
        assert!(environment(dec!(1)).validate().is_ok());
        assert_eq!(
            environment(dec!(0)).validate().map(Validated::into_inner),
            Err(ValueError::OutOfRange)
        );
    }

    #[cfg(feature = "serde")]
    #[test]
    fn new_environments_deserialize_only_when_valid_with_fixed_costs_defaulting_to_none() {
        let environment: Environment = serde_json::from_str(
            r#"{"name": " Local ", "electricity_price": "0.2016", "usage": "0.35", "labour_rate": "20"}"#,
        )
        .unwrap();

        assert_eq!(environment.name.as_str(), "Local");
        assert_eq!(environment.fixed_costs, None);
        assert_eq!(environment.labour_rate.get(), PricePerTime::new(20));

        for invalid in [
            r#"{"name": " ", "electricity_price": "0", "usage": "1", "labour_rate": "0"}"#,
            r#"{"name": "a", "electricity_price": "-1", "usage": "1", "labour_rate": "0"}"#,
            r#"{"name": "a", "electricity_price": "0", "usage": "1.01", "labour_rate": "0"}"#,
            r#"{"name": "a", "electricity_price": "0", "usage": "1", "labour_rate": "0", "fixed_costs": "-1"}"#,
        ] {
            assert!(serde_json::from_str::<Environment>(invalid).is_err(), "{invalid}");
        }
    }

    #[cfg(feature = "serde")]
    #[test]
    fn validated_environments_deserialize_only_when_their_whole_rules_hold() {
        let valid = r#"{"name": "Local", "electricity_price": "0", "usage": "0.35", "labour_rate": "0"}"#;
        let unused = r#"{"name": "Local", "electricity_price": "0", "usage": "0", "labour_rate": "0"}"#;

        assert!(serde_json::from_str::<Validated<Environment>>(valid).is_ok());
        assert!(serde_json::from_str::<Environment>(unused).is_ok());
        assert!(serde_json::from_str::<Validated<Environment>>(unused).is_err());
    }

    #[cfg(feature = "serde")]
    #[test]
    fn patches_hold_only_the_fields_sent_each_validated() {
        let patch: EnvironmentPatch = serde_json::from_str(r#"{"labour_rate": "25"}"#).unwrap();

        assert_eq!(
            patch,
            EnvironmentPatch {
                labour_rate: Some(NonNegative::new(PricePerTime::new(25)).unwrap()),
                ..EnvironmentPatch::default()
            }
        );
        assert_eq!(
            serde_json::from_str::<EnvironmentPatch>("{}").unwrap(),
            EnvironmentPatch::default()
        );
        assert!(serde_json::from_str::<EnvironmentPatch>(r#"{"usage": "2"}"#).is_err());
        assert!(serde_json::from_str::<EnvironmentPatch>(r#"{"labour_rate": null}"#).is_err());
        assert_eq!(
            serde_json::from_str::<EnvironmentPatch>(r#"{"fixed_costs": null}"#)
                .unwrap()
                .fixed_costs,
            Some(None)
        );
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn database_rejects_blank_names(pool: sqlx::PgPool) {
        for name in [" \t ", "\u{00a0}"] {
            let result = sqlx::query(
                "INSERT INTO environments (name, electricity_price, usage, labour_rate) \
                 VALUES ($1, 0.2, 0.5, 20)",
            )
            .bind(name)
            .execute(&pool)
            .await;

            assert!(
                result.unwrap_err().as_database_error().unwrap().is_check_violation(),
                "{name:?}"
            );
        }
    }
}
