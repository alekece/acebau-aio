//! Parameters read from a request's path.

use axum::extract::FromRequestParts;

use crate::response::ErrorResponse;

/// The parameters of a request's path; ones that do not parse are rejected as not found.
#[derive(FromRequestParts)]
#[from_request(via(axum::extract::Path), rejection(ErrorResponse))]
pub struct Path<T>(pub T);
