use acebau_unit::{Decimal, Fraction, PricePerEnergy, PricePerPeriod, PricePerTime};
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use crate::{Name, NonNegative, Record, ValueError};

/// The identifier of an environment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(transparent))]
#[cfg_attr(feature = "sqlx", derive(sqlx::Type), sqlx(transparent))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct EnvironmentId(pub i64);

/// A place machines run in, such as the home workshop. Prices exclude VAT.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "sqlx", derive(sqlx::FromRow))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct Environment {
    pub id: EnvironmentId,
    /// Unique among environments.
    pub name: Name,
    /// What electricity costs there, at least 0.
    pub electricity_price: NonNegative<PricePerEnergy>,
    pub utilization: Utilization,
    /// Costs of the place, such as rent, shared across its machines' printing hours, at least 0.
    pub fixed_costs: NonNegative<PricePerPeriod>,
    /// What an hour of work costs for the people who work there, at least 0.
    pub labour_rate: NonNegative<PricePerTime>,
}

impl Record for Environment {
    type Changeset = EnvironmentChangeset;
    type Id = EnvironmentId;
    type New = NewEnvironment;

    fn id(&self) -> EnvironmentId {
        self.id
    }
}

/// An environment to create. Prices exclude VAT.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Deserialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct NewEnvironment {
    /// Unique among environments.
    pub name: Name,
    /// What electricity costs there, at least 0.
    pub electricity_price: NonNegative<PricePerEnergy>,
    pub utilization: Utilization,
    /// Costs of the place, such as rent, shared across its machines' printing hours, at least 0; 0 when omitted.
    #[cfg_attr(feature = "serde", serde(default))]
    #[cfg_attr(feature = "utoipa", schema(default = "0"))]
    pub fixed_costs: NonNegative<PricePerPeriod>,
    /// What an hour of work costs for the people who work there, at least 0.
    pub labour_rate: NonNegative<PricePerTime>,
}

/// The fields of an environment to change; those left out keep their value. Prices exclude VAT.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Deserialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct EnvironmentChangeset {
    /// Unique among environments.
    #[cfg_attr(feature = "utoipa", schema(nullable = false))]
    pub name: Option<Name>,
    /// What electricity costs there, at least 0.
    #[cfg_attr(feature = "utoipa", schema(nullable = false))]
    pub electricity_price: Option<NonNegative<PricePerEnergy>>,
    #[cfg_attr(feature = "utoipa", schema(nullable = false))]
    pub utilization: Option<Utilization>,
    /// Costs of the place, such as rent, shared across its machines' printing hours, at least 0.
    #[cfg_attr(feature = "utoipa", schema(nullable = false))]
    pub fixed_costs: Option<NonNegative<PricePerPeriod>>,
    /// What an hour of work costs for the people who work there, at least 0.
    #[cfg_attr(feature = "utoipa", schema(nullable = false))]
    pub labour_rate: Option<NonNegative<PricePerTime>>,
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
    fn new_environments_deserialize_only_when_valid_with_fixed_costs_defaulting_to_0() {
        let environment: NewEnvironment = serde_json::from_str(
            r#"{"name": " Local ", "electricity_price": "0.2016", "utilization": "0.35", "labour_rate": "20"}"#,
        )
        .unwrap();

        assert_eq!(environment.name.as_str(), "Local");
        assert_eq!(environment.fixed_costs.get(), PricePerPeriod::default());
        assert_eq!(environment.labour_rate.get(), PricePerTime::new(20));

        for invalid in [
            r#"{"name": " ", "electricity_price": "0", "utilization": "1", "labour_rate": "0"}"#,
            r#"{"name": "a", "electricity_price": "-1", "utilization": "1", "labour_rate": "0"}"#,
            r#"{"name": "a", "electricity_price": "0", "utilization": "0", "labour_rate": "0"}"#,
            r#"{"name": "a", "electricity_price": "0", "utilization": "1", "labour_rate": "0", "fixed_costs": "-1"}"#,
        ] {
            assert!(serde_json::from_str::<NewEnvironment>(invalid).is_err(), "{invalid}");
        }
    }

    #[cfg(feature = "serde")]
    #[test]
    fn changesets_hold_only_the_fields_sent_each_validated() {
        let changeset: EnvironmentChangeset = serde_json::from_str(r#"{"labour_rate": "25"}"#).unwrap();

        assert_eq!(
            changeset,
            EnvironmentChangeset {
                labour_rate: Some(NonNegative::new(PricePerTime::new(25)).unwrap()),
                ..EnvironmentChangeset::default()
            }
        );
        assert_eq!(
            serde_json::from_str::<EnvironmentChangeset>("{}").unwrap(),
            EnvironmentChangeset::default()
        );
        assert!(serde_json::from_str::<EnvironmentChangeset>(r#"{"utilization": "2"}"#).is_err());
    }
}
