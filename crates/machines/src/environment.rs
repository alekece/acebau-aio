use acebau_unit::{Decimal, Fraction, PricePerEnergy, PricePerPeriod, PricePerTime};
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use crate::{Name, NonNegative, ValueError};

/// A place machines run in, such as the home workshop. Prices exclude VAT.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "sqlx", derive(sqlx::FromRow))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct Environment {
    /// Unique among environments.
    #[cfg_attr(feature = "sqlx", sqlx(try_from = "String"))]
    pub name: Name,
    /// What electricity costs there. At least 0.
    #[cfg_attr(feature = "utoipa", schema(value_type = PricePerEnergy))]
    pub electricity_price: NonNegative<PricePerEnergy>,
    #[cfg_attr(feature = "sqlx", sqlx(try_from = "Fraction"))]
    pub utilization: Utilization,
    /// Costs of the place, such as rent, shared across its machines' printing hours. At least 0.
    #[cfg_attr(feature = "utoipa", schema(value_type = PricePerPeriod))]
    pub fixed_costs: NonNegative<PricePerPeriod>,
    /// What an hour of work costs for the people who work there. At least 0.
    #[cfg_attr(feature = "utoipa", schema(value_type = PricePerTime))]
    pub labour_rate: NonNegative<PricePerTime>,
}

/// The share of time an environment's machines are expected to print, above 0 and at most 1: 0.35 for 35 %.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(try_from = "Fraction"))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct Utilization(Fraction);

impl Utilization {
    pub fn new(share: Fraction) -> Result<Self, ValueError> {
        if share <= Fraction::default() || share > Fraction::new(Decimal::ONE) {
            return Err(ValueError::UtilizationOutOfRange);
        }

        Ok(Self(share))
    }

    pub fn get(self) -> Fraction {
        self.0
    }
}

impl TryFrom<Fraction> for Utilization {
    type Error = ValueError;

    fn try_from(share: Fraction) -> Result<Self, Self::Error> {
        Self::new(share)
    }
}

#[cfg(test)]
mod tests {
    use rust_decimal::dec;

    use super::*;

    #[test]
    fn utilization_is_above_0_and_at_most_1() {
        assert_eq!(Utilization::new(Fraction::new(1)).unwrap().get(), Fraction::new(1));
        assert!(Utilization::new(Fraction::new(dec!(0.001))).is_ok());

        for share in [dec!(0), dec!(-0.5), dec!(1.01)] {
            assert_eq!(
                Utilization::new(Fraction::new(share)),
                Err(ValueError::UtilizationOutOfRange)
            );
        }
    }

    #[cfg(feature = "serde")]
    #[test]
    fn environments_deserialize_only_when_valid_and_complete() {
        let environment: Environment = serde_json::from_str(
            r#"{"name": " Local ", "electricity_price": "0.2016", "utilization": "0.35", "fixed_costs": "0", "labour_rate": "20"}"#,
        )
        .unwrap();

        assert_eq!(environment.name.as_str(), "Local");
        assert_eq!(environment.fixed_costs.get(), PricePerPeriod::default());
        assert_eq!(environment.labour_rate.get(), PricePerTime::new(20));

        for invalid in [
            r#"{"name": " ", "electricity_price": "0", "utilization": "1", "fixed_costs": "0", "labour_rate": "0"}"#,
            r#"{"name": "a", "electricity_price": "-1", "utilization": "1", "fixed_costs": "0", "labour_rate": "0"}"#,
            r#"{"name": "a", "electricity_price": "0", "utilization": "0", "fixed_costs": "0", "labour_rate": "0"}"#,
            r#"{"name": "a", "electricity_price": "0", "utilization": "1", "fixed_costs": "-1", "labour_rate": "0"}"#,
            r#"{"name": "a", "electricity_price": "0", "utilization": "1", "labour_rate": "0"}"#,
        ] {
            assert!(serde_json::from_str::<Environment>(invalid).is_err(), "{invalid}");
        }
    }
}
