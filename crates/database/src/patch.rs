//! How patches read their fields.

use serde::{Deserialize, Deserializer};

/// Reads a patch field: one left out of the patch stays unchanged, and one present must hold a value, null being
/// refused.
pub(crate) fn deserialize_present<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    T::deserialize(deserializer).map(Some)
}
