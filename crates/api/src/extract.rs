//! Request extractors whose rejections answer with the shared error response.

use axum::extract::{FromRequest, FromRequestParts};

use crate::response::ErrorResponse;

/// A JSON request body; a malformed one is rejected as invalid input.
#[derive(FromRequest)]
#[from_request(via(axum::Json), rejection(ErrorResponse))]
pub struct Json<T>(pub T);

/// The parameters of a request's path; ones that do not parse are rejected as not found.
#[derive(FromRequestParts)]
#[from_request(via(axum::extract::Path), rejection(ErrorResponse))]
pub struct Path<T>(pub T);
