//! Machines, their models and the environments they run in.

use acebau_unit::{Decimal, Fraction, Power, PricePerEnergy, PricePerHour, PricePerYear, Time};
use thiserror::Error;

/// Why an environment's fields were rejected.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum EnvironmentError {
    #[error("the name is empty")]
    EmptyName,
    #[error("the name contains a NUL character")]
    NulInName,
    #[error("the electricity price is negative")]
    NegativeElectricityPrice,
    #[error("the utilization rate is not above 0 and at most 1")]
    UtilizationOutOfRange,
    #[error("the fixed costs are negative")]
    NegativeFixedCosts,
    #[error("the labour rate is negative")]
    NegativeLabourRate,
}

/// Why a model's fields were rejected.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum ModelError {
    #[error("the brand is empty")]
    EmptyBrand,
    #[error("the brand contains a NUL character")]
    NulInBrand,
    #[error("the name is empty")]
    EmptyName,
    #[error("the name contains a NUL character")]
    NulInName,
    #[error("the power is not above 0")]
    NonPositivePower,
    #[error("the lifetime is not above 0")]
    NonPositiveLifetime,
    #[error("the maintenance is negative")]
    NegativeMaintenance,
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
    /// Validates an environment's fields: a name that is not blank, once trimmed, and holds no NUL character; prices and rates that are not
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

        if name.contains('\0') {
            return Err(EnvironmentError::NulInName);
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

/// A printer model machines are bought as, such as the Bambu Lab H2D, as stored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Model {
    pub id: i64,
    pub fields: ModelFields,
}

/// The valid fields of a model, as created or replaced. Prices exclude VAT.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelFields {
    brand: String,
    name: String,
    power: Power,
    lifetime: Time,
    maintenance: PricePerYear,
}

impl ModelFields {
    /// Validates a model's fields: a brand and a name that are not blank, once trimmed, and hold no NUL character; a
    /// power and a lifetime
    /// above 0; and a maintenance that is not negative.
    pub fn new(
        brand: &str,
        name: &str,
        power: Power,
        lifetime: Time,
        maintenance: PricePerYear,
    ) -> Result<Self, ModelError> {
        let brand = brand.trim();
        let name = name.trim();

        if brand.is_empty() {
            return Err(ModelError::EmptyBrand);
        }

        if brand.contains('\0') {
            return Err(ModelError::NulInBrand);
        }

        if name.is_empty() {
            return Err(ModelError::EmptyName);
        }

        if name.contains('\0') {
            return Err(ModelError::NulInName);
        }

        if power.value() <= Decimal::ZERO {
            return Err(ModelError::NonPositivePower);
        }

        if lifetime.value() <= Decimal::ZERO {
            return Err(ModelError::NonPositiveLifetime);
        }

        if maintenance.value() < Decimal::ZERO {
            return Err(ModelError::NegativeMaintenance);
        }

        Ok(Self {
            brand: brand.to_owned(),
            name: name.to_owned(),
            power,
            lifetime,
            maintenance,
        })
    }

    /// The brand; with the name, unique among models.
    pub fn brand(&self) -> &str {
        &self.brand
    }

    /// The name within the brand; with the brand, unique among models.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The average power a machine of this model draws while printing.
    pub fn power(&self) -> Power {
        self.power
    }

    /// The printing time a machine of this model is expected to last.
    pub fn lifetime(&self) -> Time {
        self.lifetime
    }

    /// What a machine of this model costs to maintain each year.
    pub fn maintenance(&self) -> PricePerYear {
        self.maintenance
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
                EnvironmentFields::with("a\0b", 0, half, 0, 0),
                EnvironmentError::NulInName,
            ),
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

    impl ModelFields {
        fn with(brand: &str, name: &str, power: i64, lifetime: i64, maintenance: i64) -> Result<Self, ModelError> {
            Self::new(
                brand,
                name,
                Power::new(power.into()),
                Time::new(lifetime.into()),
                PricePerYear::new(maintenance.into()),
            )
        }
    }

    #[test]
    fn valid_model_fields_keep_their_values_and_a_trimmed_brand_and_name() {
        let fields = ModelFields::with(" Bambu Lab ", " H2D  ", 200, 78_840_000, 0).unwrap();

        assert_eq!(fields.brand(), "Bambu Lab");
        assert_eq!(fields.name(), "H2D");
        assert_eq!(fields.power(), Power::new(Decimal::from(200)));
        assert_eq!(fields.lifetime(), Time::new(Decimal::from(78_840_000)));
        assert_eq!(fields.maintenance(), PricePerYear::new(Decimal::ZERO));
    }

    #[test]
    fn invalid_model_fields_are_rejected() {
        let cases = [
            (ModelFields::with(" ", "H2D", 1, 1, 0), ModelError::EmptyBrand),
            (ModelFields::with("Bambu\0Lab", "H2D", 1, 1, 0), ModelError::NulInBrand),
            (ModelFields::with("Bambu Lab", " ", 1, 1, 0), ModelError::EmptyName),
            (ModelFields::with("Bambu Lab", "H\0D", 1, 1, 0), ModelError::NulInName),
            (
                ModelFields::with("Bambu Lab", "H2D", 0, 1, 0),
                ModelError::NonPositivePower,
            ),
            (
                ModelFields::with("Bambu Lab", "H2D", 1, 0, 0),
                ModelError::NonPositiveLifetime,
            ),
            (
                ModelFields::with("Bambu Lab", "H2D", 1, -1, 0),
                ModelError::NonPositiveLifetime,
            ),
            (
                ModelFields::with("Bambu Lab", "H2D", 1, 1, -1),
                ModelError::NegativeMaintenance,
            ),
        ];

        for (result, error) in cases {
            assert_eq!(result, Err(error));
        }
    }
}
