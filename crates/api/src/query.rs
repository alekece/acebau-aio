//! Parameters read from a request's query.

use axum::extract::FromRequestParts;

use crate::response::ErrorResponse;

/// The parameters of a request's query; ones that do not parse are rejected as invalid input.
#[derive(FromRequestParts)]
#[from_request(via(axum::extract::Query), rejection(ErrorResponse))]
pub struct Query<T>(pub T);
