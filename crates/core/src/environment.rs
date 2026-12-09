use acebau_unit::{Decimal, Fraction, PricePerEnergy, PricePerPeriod, PricePerTime};
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use struct_patch::Patch;

use crate::{Entity, Name, NonNegative, ValueError};

/// The identifier of an environment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(transparent))]
#[cfg_attr(feature = "sqlx", derive(sqlx::Type), sqlx(transparent))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct EnvironmentId(pub i64);

/// A place machines run in, such as the home workshop. Prices exclude VAT.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "sqlx", derive(sqlx::FromRow))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
#[derive(Patch)]
#[patch(attribute(derive(Debug, Default, PartialEq)))]
#[patch(attribute(cfg_attr(feature = "serde", derive(Deserialize))))]
#[patch(attribute(cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))))]
pub struct Environment {
    /// Unique among environments.
    #[patch(attribute(cfg_attr(feature = "serde", serde(default, deserialize_with = "crate::deserialize_present"))))]
    #[patch(attribute(cfg_attr(feature = "utoipa", schema(nullable = false))))]
    pub name: Name,
    /// What electricity costs there, at least 0.
    #[patch(attribute(cfg_attr(feature = "serde", serde(default, deserialize_with = "crate::deserialize_present"))))]
    #[patch(attribute(cfg_attr(feature = "utoipa", schema(nullable = false))))]
    pub electricity_price: NonNegative<PricePerEnergy>,
    #[patch(attribute(cfg_attr(feature = "serde", serde(default, deserialize_with = "crate::deserialize_present"))))]
    #[patch(attribute(cfg_attr(feature = "utoipa", schema(nullable = false))))]
    pub utilization: Utilization,
    /// Costs of the place, such as rent, shared across its machines' printing hours, at least 0.
    #[cfg_attr(feature = "serde", serde(default))]
    #[patch(attribute(cfg_attr(feature = "serde", serde(default, with = "::serde_with::rust::double_option"))))]
    #[patch(attribute(cfg_attr(feature = "utoipa", schema(nullable = true))))]
    pub fixed_costs: Option<NonNegative<PricePerPeriod>>,
    /// What an hour of work costs for the people who work there, at least 0.
    #[patch(attribute(cfg_attr(feature = "serde", serde(default, deserialize_with = "crate::deserialize_present"))))]
    #[patch(attribute(cfg_attr(feature = "utoipa", schema(nullable = false))))]
    pub labour_rate: NonNegative<PricePerTime>,
}

impl Entity for Environment {
    const RECORD_NAME: &'static str = "EnvironmentRecord";
    type Id = EnvironmentId;
    type Patch = EnvironmentPatch;
}

/// The share of time an environment's machines are expected to print, above 0 and at most 1: 0.35 for 35 %.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(try_from = "Fraction"))]
#[cfg_attr(feature = "sqlx", derive(sqlx::Type), sqlx(transparent, no_pg_array))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct Utilization(Fraction);

impl Utilization {
    pub fn new(share: Fraction) -> Result<Self, ValueError> {
        if share <= Fraction::default() || share > Fraction::new(Decimal::ONE) {
            return Err(ValueError::OutOfRange);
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
            assert_eq!(Utilization::new(Fraction::new(share)), Err(ValueError::OutOfRange));
        }
    }

    #[cfg(feature = "serde")]
    #[test]
    fn new_environments_deserialize_only_when_valid_with_fixed_costs_defaulting_to_none() {
        let environment: Environment = serde_json::from_str(
            r#"{"name": " Local ", "electricity_price": "0.2016", "utilization": "0.35", "labour_rate": "20"}"#,
        )
        .unwrap();

        assert_eq!(environment.name.as_str(), "Local");
        assert_eq!(environment.fixed_costs, None);
        assert_eq!(environment.labour_rate.get(), PricePerTime::new(20));

        for invalid in [
            r#"{"name": " ", "electricity_price": "0", "utilization": "1", "labour_rate": "0"}"#,
            r#"{"name": "a", "electricity_price": "-1", "utilization": "1", "labour_rate": "0"}"#,
            r#"{"name": "a", "electricity_price": "0", "utilization": "0", "labour_rate": "0"}"#,
            r#"{"name": "a", "electricity_price": "0", "utilization": "1", "labour_rate": "0", "fixed_costs": "-1"}"#,
        ] {
            assert!(serde_json::from_str::<Environment>(invalid).is_err(), "{invalid}");
        }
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
        assert!(serde_json::from_str::<EnvironmentPatch>(r#"{"utilization": "2"}"#).is_err());
        assert!(serde_json::from_str::<EnvironmentPatch>(r#"{"labour_rate": null}"#).is_err());
        assert_eq!(
            serde_json::from_str::<EnvironmentPatch>(r#"{"fixed_costs": null}"#)
                .unwrap()
                .fixed_costs,
            Some(None)
        );
    }
}
