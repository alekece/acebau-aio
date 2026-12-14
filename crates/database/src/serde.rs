//! Default values for fields that serde reads.

/// `true`, for a boolean field that is true when left out.
pub const fn boolean_true() -> bool {
    true
}
