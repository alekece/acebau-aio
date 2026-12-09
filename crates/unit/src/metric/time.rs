use crate::{Decimal, Metric, Unit};

/// An amount of working time, stored in hours.
pub type Time = Metric<TimeUnit>;

/// A unit of working time, such as the hours a person spends on a piece or a machine prints.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum TimeUnit {
    #[default]
    Hour,
}

impl Unit for TimeUnit {
    const NAME: &'static str = "Time";

    fn factor(self) -> Decimal {
        Decimal::ONE
    }

    fn symbol(self) -> Option<&'static str> {
        Some("h")
    }

    fn largest() -> Self {
        Self::Hour
    }
}

impl Time {
    pub fn from_hours(value: impl Into<Decimal>) -> Self {
        Self::with_unit(value, TimeUnit::Hour)
    }
}
