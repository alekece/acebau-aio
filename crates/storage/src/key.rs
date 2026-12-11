use std::{fmt, path::Path, str::FromStr};

use crate::StorageError;

/// The opaque key content is kept under, given by the storage when it keeps it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct StorageKey(String);

impl StorageKey {
    const LENGTH: usize = 32;

    pub(crate) fn generate() -> Self {
        Self(format!("{:032x}", fastrand::u128(..)))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for StorageKey {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

/// A key the storage gave. Fails with [`StorageError::InvalidKey`] for any other text.
impl FromStr for StorageKey {
    type Err = StorageError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let given = text.len() == Self::LENGTH && text.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'));

        if !given {
            return Err(StorageError::InvalidKey);
        }

        Ok(Self(text.to_owned()))
    }
}

/// The key as the name of a path component.
impl AsRef<Path> for StorageKey {
    fn as_ref(&self) -> &Path {
        Path::new(&self.0)
    }
}

impl From<StorageKey> for String {
    fn from(key: StorageKey) -> Self {
        key.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_keys_the_storage_gives_are_read() {
        for text in [
            "",
            "..",
            "../etc/passwd",
            "0123456789abcdef0123456789ABCDEF",
            "0123456789abcdef",
        ] {
            assert!(text.parse::<StorageKey>().is_err(), "{text:?}");
        }

        assert!(StorageKey::generate().as_str().parse::<StorageKey>().is_ok());
    }
}
