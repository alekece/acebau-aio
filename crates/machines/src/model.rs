use acebau_unit::{Power, PricePerPeriod, Time};
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use crate::{Name, NonNegative, Positive};

/// A printer model machines are bought as, such as the Bambu Lab H2D. Prices exclude VAT.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "sqlx", derive(sqlx::FromRow))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct Model {
    /// With the name, unique among models.
    #[cfg_attr(feature = "sqlx", sqlx(try_from = "String"))]
    pub brand: Name,
    /// The name within the brand.
    #[cfg_attr(feature = "sqlx", sqlx(try_from = "String"))]
    pub name: Name,
    /// The average power a machine of this model draws while printing. Above 0.
    #[cfg_attr(feature = "utoipa", schema(value_type = Power))]
    pub power: Positive<Power>,
    /// The printing hours a machine of this model is expected to last. Above 0.
    #[cfg_attr(feature = "utoipa", schema(value_type = Time))]
    pub lifetime: Positive<Time>,
    /// What a machine of this model costs to maintain. At least 0; 0 when omitted, so clearing it never fails.
    #[cfg_attr(feature = "serde", serde(default))]
    #[cfg_attr(feature = "utoipa", schema(value_type = PricePerPeriod, required = true))]
    pub maintenance: NonNegative<PricePerPeriod>,
}

#[cfg(all(test, feature = "serde"))]
mod tests {
    use acebau_unit::{PowerMetric, TimeMetric};
    use rust_decimal::dec;

    use super::*;

    #[test]
    fn models_deserialize_only_when_valid_with_maintenance_defaulting_to_0() {
        let model: Model =
            serde_json::from_str(r#"{"brand": " Bambu Lab ", "name": " H2D ", "power": "200", "lifetime": "21900"}"#)
                .unwrap();

        assert_eq!(model.brand.as_str(), "Bambu Lab");
        assert_eq!(model.name.as_str(), "H2D");
        assert_eq!(model.power.get(), Power::from_kilowatts(dec!(0.2)));
        assert_eq!(model.lifetime.get(), Time::from_hours(21_900));
        assert_eq!(model.maintenance.get(), PricePerPeriod::default());

        for invalid in [
            r#"{"brand": " ", "name": "H2D", "power": "1", "lifetime": "1", "maintenance": "0"}"#,
            r#"{"brand": "a", "name": "H\u0000D", "power": "1", "lifetime": "1", "maintenance": "0"}"#,
            r#"{"brand": "a", "name": "H2D", "power": "0", "lifetime": "1", "maintenance": "0"}"#,
            r#"{"brand": "a", "name": "H2D", "power": "1", "lifetime": "-1", "maintenance": "0"}"#,
            r#"{"brand": "a", "name": "H2D", "power": "1", "lifetime": "1", "maintenance": "-1"}"#,
        ] {
            assert!(serde_json::from_str::<Model>(invalid).is_err(), "{invalid}");
        }
    }
}
