use crate::{Decimal, Metric, Unit};

/// An amount of data, such as a file's size, stored in bytes.
pub type DataSize = Metric<DataSizeUnit>;

/// A unit of data.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DataSizeUnit {
    #[default]
    Byte,
    Kibibyte,
    Mebibyte,
    Gibibyte,
}

impl Unit for DataSizeUnit {
    const NAME: &'static str = "DataSize";
    const UNITS: &'static [Self] = &[Self::Byte, Self::Kibibyte, Self::Mebibyte, Self::Gibibyte];

    fn factor(self) -> Decimal {
        match self {
            Self::Byte => Decimal::ONE,
            Self::Kibibyte => Decimal::from(1u64 << 10),
            Self::Mebibyte => Decimal::from(1u64 << 20),
            Self::Gibibyte => Decimal::from(1u64 << 30),
        }
    }

    fn symbol(self) -> Option<&'static str> {
        Some(match self {
            Self::Byte => "B",
            Self::Kibibyte => "KiB",
            Self::Mebibyte => "MiB",
            Self::Gibibyte => "GiB",
        })
    }
}

impl DataSize {
    pub fn from_bytes(value: impl Into<Decimal>) -> Self {
        Self::with_unit(value, DataSizeUnit::Byte)
    }

    pub fn from_kibibytes(value: impl Into<Decimal>) -> Self {
        Self::with_unit(value, DataSizeUnit::Kibibyte)
    }

    pub fn from_mebibytes(value: impl Into<Decimal>) -> Self {
        Self::with_unit(value, DataSizeUnit::Mebibyte)
    }

    pub fn from_gibibytes(value: impl Into<Decimal>) -> Self {
        Self::with_unit(value, DataSizeUnit::Gibibyte)
    }
}
