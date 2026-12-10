use crate::{Decimal, Metric, Unit};

/// A length of calendar time, stored in months.
pub type Period = Metric<PeriodUnit>;

/// A calendar period, over which recurring costs such as rent are paid.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum PeriodUnit {
    #[default]
    Month,
    Year,
}

impl Unit for PeriodUnit {
    const NAME: &'static str = "Period";
    const UNITS: &'static [Self] = &[Self::Month, Self::Year];

    fn factor(self) -> Decimal {
        match self {
            Self::Month => Decimal::ONE,
            Self::Year => Decimal::from(12),
        }
    }

    fn symbol(self) -> Option<&'static str> {
        Some(match self {
            Self::Month => "mo",
            Self::Year => "yr",
        })
    }

    fn largest() -> Self {
        Self::Year
    }
}

impl Period {
    pub fn from_months(value: impl Into<Decimal>) -> Self {
        Self::with_unit(value, PeriodUnit::Month)
    }

    pub fn from_years(value: impl Into<Decimal>) -> Self {
        Self::with_unit(value, PeriodUnit::Year)
    }
}
