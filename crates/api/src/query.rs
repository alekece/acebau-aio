//! Parameters read from a request's query.

use axum::extract::FromRequestParts;
use serde::Deserialize;

use crate::response::ErrorResponse;

/// The parameters of a request's query; ones that do not parse are rejected as invalid input.
#[derive(FromRequestParts)]
#[from_request(via(axum::extract::Query), rejection(ErrorResponse))]
pub struct Query<T>(pub T);

/// What takes the place of a record being deleted.
#[derive(Debug, Deserialize)]
pub struct Replacement<I> {
    /// Another record of the same kind, which every item referring to the deleted one takes instead.
    pub replacement_id: Option<I>,
}
