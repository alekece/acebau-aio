//! Printer models and their PostgreSQL storage.

use acebau_unit::{Power, PricePerPeriod, Time};
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use struct_patch::Patch;

use crate::{
    Apply, Database, Entity, Error, Record, Repository, Validated,
    types::{NonBlank, NonNegative, Positive},
};

/// The identifier of a model.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, sqlx::Type)]
#[sqlx(transparent)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(transparent))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct ModelId(pub i64);

/// A printer model machines are bought as, such as the Bambu Lab H2D. Prices exclude VAT.
#[derive(Debug, Clone, PartialEq, Eq, Patch, sqlx::FromRow)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
#[patch(attribute(cfg_attr(
    feature = "serde",
    serde_with::apply(
        Option<Option<_>> => #[serde(default, with = "::serde_with::rust::double_option")],
        Option<NonBlank> => #[serde(default, deserialize_with = "crate::types::deserialize_present")],
        Option<Positive<_>> => #[serde(default, deserialize_with = "crate::types::deserialize_present")],
    )
)))]
#[patch(attribute(cfg_attr(
    feature = "utoipa",
    serde_with::apply(
        Option<Option<_>> => #[schema(nullable = true)],
        Option<NonBlank> => #[schema(nullable = false)],
        Option<Positive<_>> => #[schema(nullable = false)],
    )
)))]
#[patch(attribute(derive(Debug, Default, PartialEq)))]
#[patch(attribute(cfg_attr(feature = "serde", derive(Deserialize))))]
#[patch(attribute(cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))))]
pub struct Model {
    /// With the name, unique among models.
    pub brand: NonBlank,
    /// The name within the brand.
    pub name: NonBlank,
    /// The average power a machine of this model draws while printing, above 0.
    pub power: Positive<Power>,
    /// The printing hours a machine of this model is expected to last, above 0.
    pub lifetime: Positive<Time>,
    /// What a machine of this model costs to maintain, at least 0.
    #[cfg_attr(feature = "serde", serde(default))]
    pub maintenance: Option<NonNegative<PricePerPeriod>>,
}

impl Entity for Model {
    type Id = ModelId;
    type Patch = ModelPatch;
}

impl Repository<Model> for Database {
    async fn fetch_all(&self) -> Result<Vec<Record<Model>>, Error> {
        let records = sqlx::query_as("SELECT * FROM models ORDER BY brand, name")
            .fetch_all(&self.pool)
            .await?;

        Ok(records)
    }

    async fn fetch_by_id(&self, id: ModelId) -> Result<Record<Model>, Error> {
        sqlx::query_as("SELECT * FROM models WHERE id = $1")
            .bind(id)
            .fetch_optional(&self.pool)
            .await?
            .ok_or(Error::NotFound)
    }

    async fn insert(&self, entity: &Validated<Model>) -> Result<Record<Model>, Error> {
        let model: &Model = entity;

        let id = sqlx::query_scalar(
            "INSERT INTO models (brand, name, power, lifetime, maintenance) \
             VALUES ($1, $2, $3, $4, $5) RETURNING id",
        )
        .bind(&model.brand)
        .bind(&model.name)
        .bind(model.power)
        .bind(model.lifetime)
        .bind(model.maintenance)
        .fetch_one(&self.pool)
        .await?;

        Ok(Record {
            id,
            data: model.clone(),
        })
    }

    async fn update(&self, id: ModelId, patch: ModelPatch) -> Result<Record<Model>, Error> {
        let query = "UPDATE models SET \
                     brand = $2, \
                     name = $3, \
                     power = $4, \
                     lifetime = $5, \
                     maintenance = $6 \
                     WHERE id = $1";
        let mut transaction = self.pool.begin().await?;

        let record: Record<Model> = sqlx::query_as("SELECT * FROM models WHERE id = $1 FOR UPDATE")
            .bind(id)
            .fetch_optional(&mut *transaction)
            .await?
            .ok_or(Error::NotFound)?;

        let validated = patch.apply(record.data).validate()?;
        let model: &Model = &validated;

        sqlx::query(query)
            .bind(id)
            .bind(&model.brand)
            .bind(&model.name)
            .bind(model.power)
            .bind(model.lifetime)
            .bind(model.maintenance)
            .execute(&mut *transaction)
            .await?;

        transaction.commit().await?;

        Ok(Record {
            id,
            data: validated.into_inner(),
        })
    }

    async fn delete(&self, id: ModelId) -> Result<(), Error> {
        let result = sqlx::query("DELETE FROM models WHERE id = $1")
            .bind(id)
            .execute(&self.pool)
            .await?;

        if result.rows_affected() == 0 {
            return Err(Error::NotFound);
        }

        Ok(())
    }
}

#[cfg(all(test, feature = "serde"))]
mod tests {
    use rust_decimal::dec;

    use super::*;

    #[test]
    fn models_deserialize_only_when_valid_with_maintenance_defaulting_to_none() {
        let model: Model =
            serde_json::from_str(r#"{"brand": " Bambu Lab ", "name": " H2D ", "power": "200", "lifetime": "21900"}"#)
                .unwrap();

        assert_eq!(model.brand.as_str(), "Bambu Lab");
        assert_eq!(model.name.as_str(), "H2D");
        assert_eq!(model.power.get(), Power::from_kilowatts(dec!(0.2)));
        assert_eq!(model.lifetime.get(), Time::from_hours(21_900));
        assert_eq!(model.maintenance, None);

        for invalid in [
            r#"{"brand": " ", "name": "H2D", "power": "1", "lifetime": "1"}"#,
            r#"{"brand": "a", "name": "H2D", "power": "0", "lifetime": "1"}"#,
            r#"{"brand": "a", "name": "H2D", "power": "1", "lifetime": "-1"}"#,
            r#"{"brand": "a", "name": "H2D", "power": "1", "lifetime": "1", "maintenance": "-1"}"#,
        ] {
            assert!(serde_json::from_str::<Model>(invalid).is_err(), "{invalid}");
        }
    }

    #[test]
    fn patches_hold_only_the_fields_sent_each_validated() {
        let patch: ModelPatch = serde_json::from_str(r#"{"maintenance": "165"}"#).unwrap();

        assert_eq!(
            patch,
            ModelPatch {
                maintenance: Some(Some(NonNegative::new(PricePerPeriod::new(165)).unwrap())),
                ..ModelPatch::default()
            }
        );
        assert!(serde_json::from_str::<ModelPatch>(r#"{"power": "0"}"#).is_err());
        assert!(serde_json::from_str::<ModelPatch>(r#"{"power": null}"#).is_err());
        assert_eq!(
            serde_json::from_str::<ModelPatch>(r#"{"maintenance": null}"#)
                .unwrap()
                .maintenance,
            Some(None)
        );
    }
}
