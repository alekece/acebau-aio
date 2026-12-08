use acebau_unit::{Power, PricePerPeriod, Time};
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use crate::{Name, NonNegative, Positive, Record};

/// The identifier of a model.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(transparent))]
#[cfg_attr(feature = "sqlx", derive(sqlx::Type), sqlx(transparent))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct ModelId(pub i64);

/// A printer model machines are bought as, such as the Bambu Lab H2D. Prices exclude VAT.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "sqlx", derive(sqlx::FromRow))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct Model {
    pub id: ModelId,
    /// With the name, unique among models.
    pub brand: Name,
    /// The name within the brand.
    pub name: Name,
    /// The average power a machine of this model draws while printing, above 0.
    pub power: Positive<Power>,
    /// The printing hours a machine of this model is expected to last, above 0.
    pub lifetime: Positive<Time>,
    /// What a machine of this model costs to maintain, at least 0.
    pub maintenance: NonNegative<PricePerPeriod>,
}

impl Record for Model {
    type Changeset = ModelChangeset;
    type Id = ModelId;
    type New = NewModel;

    fn id(&self) -> ModelId {
        self.id
    }
}

/// A model to create. Prices exclude VAT.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Deserialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct NewModel {
    /// With the name, unique among models.
    pub brand: Name,
    /// The name within the brand.
    pub name: Name,
    /// The average power a machine of this model draws while printing, above 0.
    pub power: Positive<Power>,
    /// The printing hours a machine of this model is expected to last, above 0.
    pub lifetime: Positive<Time>,
    /// What a machine of this model costs to maintain, at least 0; 0 when omitted.
    #[cfg_attr(feature = "serde", serde(default))]
    #[cfg_attr(feature = "utoipa", schema(default = "0"))]
    pub maintenance: NonNegative<PricePerPeriod>,
}

/// The fields of a model to change; those left out keep their value. Prices exclude VAT.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Deserialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct ModelChangeset {
    /// With the name, unique among models.
    #[cfg_attr(feature = "utoipa", schema(nullable = false))]
    pub brand: Option<Name>,
    /// The name within the brand.
    #[cfg_attr(feature = "utoipa", schema(nullable = false))]
    pub name: Option<Name>,
    /// The average power a machine of this model draws while printing, above 0.
    #[cfg_attr(feature = "utoipa", schema(nullable = false))]
    pub power: Option<Positive<Power>>,
    /// The printing hours a machine of this model is expected to last, above 0.
    #[cfg_attr(feature = "utoipa", schema(nullable = false))]
    pub lifetime: Option<Positive<Time>>,
    /// What a machine of this model costs to maintain, at least 0.
    #[cfg_attr(feature = "utoipa", schema(nullable = false))]
    pub maintenance: Option<NonNegative<PricePerPeriod>>,
}

#[cfg(all(test, feature = "serde"))]
mod tests {
    use rust_decimal::dec;

    use super::*;

    #[test]
    fn new_models_deserialize_only_when_valid_with_maintenance_defaulting_to_0() {
        let model: NewModel =
            serde_json::from_str(r#"{"brand": " Bambu Lab ", "name": " H2D ", "power": "200", "lifetime": "21900"}"#)
                .unwrap();

        assert_eq!(model.brand.as_str(), "Bambu Lab");
        assert_eq!(model.name.as_str(), "H2D");
        assert_eq!(model.power.get(), Power::from_kilowatts(dec!(0.2)));
        assert_eq!(model.lifetime.get(), Time::from_hours(21_900));
        assert_eq!(model.maintenance.get(), PricePerPeriod::default());

        for invalid in [
            r#"{"brand": " ", "name": "H2D", "power": "1", "lifetime": "1"}"#,
            r#"{"brand": "a", "name": "H\u0000D", "power": "1", "lifetime": "1"}"#,
            r#"{"brand": "a", "name": "H2D", "power": "0", "lifetime": "1"}"#,
            r#"{"brand": "a", "name": "H2D", "power": "1", "lifetime": "-1"}"#,
            r#"{"brand": "a", "name": "H2D", "power": "1", "lifetime": "1", "maintenance": "-1"}"#,
        ] {
            assert!(serde_json::from_str::<NewModel>(invalid).is_err(), "{invalid}");
        }
    }

    #[test]
    fn changesets_hold_only_the_fields_sent_each_validated() {
        let changeset: ModelChangeset = serde_json::from_str(r#"{"maintenance": "165"}"#).unwrap();

        assert_eq!(
            changeset,
            ModelChangeset {
                maintenance: Some(NonNegative::new(PricePerPeriod::new(165)).unwrap()),
                ..ModelChangeset::default()
            }
        );
        assert!(serde_json::from_str::<ModelChangeset>(r#"{"power": "0"}"#).is_err());
    }
}
