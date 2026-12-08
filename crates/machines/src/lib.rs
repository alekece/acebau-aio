//! Machines, their models and the environments they run in.

use acebau_unit::{Decimal, Fraction, PricePerEnergy, PricePerHour, PricePerYear};
use thiserror::Error;

/// Why an environment's fields were rejected.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum EnvironmentError {
    #[error("the name is empty")]
    EmptyName,
    #[error("the electricity price is negative")]
    NegativeElectricityPrice,
    #[error("the utilization rate is not above 0 and at most 1")]
    UtilizationOutOfRange,
    #[error("the fixed costs are negative")]
    NegativeFixedCosts,
    #[error("the labour rate is negative")]
    NegativeLabourRate,
}

/// A place machines run in, such as the home workshop, as stored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Environment {
    pub id: i64,
    pub fields: EnvironmentFields,
}

/// The valid fields of an environment, as created or replaced. Prices exclude VAT.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnvironmentFields {
    name: String,
    electricity_price: PricePerEnergy,
    utilization: Fraction,
    fixed_costs: PricePerYear,
    labour_rate: PricePerHour,
}

impl EnvironmentFields {
    /// Validates an environment's fields: a name that is not blank, once trimmed; prices and rates that are not
    /// negative; and a utilization rate above 0 and at most 1, the share of time its machines print.
    pub fn new(
        name: &str,
        electricity_price: PricePerEnergy,
        utilization: Fraction,
        fixed_costs: PricePerYear,
        labour_rate: PricePerHour,
    ) -> Result<Self, EnvironmentError> {
        let name = name.trim();

        if name.is_empty() {
            return Err(EnvironmentError::EmptyName);
        }

        if electricity_price.value() < Decimal::ZERO {
            return Err(EnvironmentError::NegativeElectricityPrice);
        }

        if utilization.value() <= Decimal::ZERO || utilization.value() > Decimal::ONE {
            return Err(EnvironmentError::UtilizationOutOfRange);
        }

        if fixed_costs.value() < Decimal::ZERO {
            return Err(EnvironmentError::NegativeFixedCosts);
        }

        if labour_rate.value() < Decimal::ZERO {
            return Err(EnvironmentError::NegativeLabourRate);
        }

        Ok(Self {
            name: name.to_owned(),
            electricity_price,
            utilization,
            fixed_costs,
            labour_rate,
        })
    }

    /// The name, unique among environments.
    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn electricity_price(&self) -> PricePerEnergy {
        self.electricity_price
    }

    /// The share of time the environment's machines are expected to print.
    pub fn utilization(&self) -> Fraction {
        self.utilization
    }

    /// Costs of the place, such as rent, shared across its machines' printing hours.
    pub fn fixed_costs(&self) -> PricePerYear {
        self.fixed_costs
    }

    /// What an hour of work costs for the people who work there.
    pub fn labour_rate(&self) -> PricePerHour {
        self.labour_rate
    }
}

#[cfg(test)]
mod tests {
    use acebau_unit::Decimal;

    use super::*;

    impl EnvironmentFields {
        fn with(
            name: &str,
            electricity_price: i64,
            utilization: Decimal,
            fixed_costs: i64,
            labour_rate: i64,
        ) -> Result<Self, EnvironmentError> {
            Self::new(
                name,
                PricePerEnergy::new(electricity_price.into()),
                Fraction::new(utilization),
                PricePerYear::new(fixed_costs.into()),
                PricePerHour::new(labour_rate.into()),
            )
        }
    }

    #[test]
    fn valid_fields_keep_their_values_and_a_trimmed_name() {
        let fields = EnvironmentFields::with("  Local Lorient ", 0, Decimal::ONE, 0, 20).unwrap();

        assert_eq!(fields.name(), "Local Lorient");
        assert_eq!(fields.utilization(), Fraction::new(Decimal::ONE));
        assert_eq!(fields.labour_rate(), PricePerHour::new(Decimal::from(20)));
    }

    #[test]
    fn invalid_fields_are_rejected() {
        let half = Decimal::new(5, 1);
        let cases = [
            (EnvironmentFields::with(" ", 0, half, 0, 0), EnvironmentError::EmptyName),
            (
                EnvironmentFields::with("a", -1, half, 0, 0),
                EnvironmentError::NegativeElectricityPrice,
            ),
            (
                EnvironmentFields::with("a", 0, Decimal::ZERO, 0, 0),
                EnvironmentError::UtilizationOutOfRange,
            ),
            (
                EnvironmentFields::with("a", 0, Decimal::new(101, 2), 0, 0),
                EnvironmentError::UtilizationOutOfRange,
            ),
            (
                EnvironmentFields::with("a", 0, half, -1, 0),
                EnvironmentError::NegativeFixedCosts,
            ),
            (
                EnvironmentFields::with("a", 0, half, 0, -1),
                EnvironmentError::NegativeLabourRate,
            ),
        ];

        for (result, error) in cases {
            assert_eq!(result, Err(error));
        }
    }
}
