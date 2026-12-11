use crate::{Decimal, Metric, Unit};

/// An amount of data, such as a file's size, stored in bytes.
pub type DataSize = Metric<DataSizeUnit>;

/// A unit of data.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum DataSizeUnit {
    #[default]
    Byte,
}

impl Unit for DataSizeUnit {
    const NAME: &'static str = "DataSize";
    const UNITS: &'static [Self] = &[Self::Byte];

    fn factor(self) -> Decimal {
        Decimal::ONE
    }

    fn symbol(self) -> Option<&'static str> {
        Some("B")
    }

    fn largest() -> Self {
        Self::Byte
    }
}

impl DataSize {
    pub fn from_bytes(value: impl Into<Decimal>) -> Self {
        Self::with_unit(value, DataSizeUnit::Byte)
    }
}
