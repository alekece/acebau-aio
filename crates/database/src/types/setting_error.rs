use thiserror::Error;

/// Why a setting cannot be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum SettingError {
    #[error("the setting is not an exact decimal number")]
    NotADecimal,
    #[error("the setting is out of its range")]
    OutOfRange,
}
