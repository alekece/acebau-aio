//! JSON bodies, read from requests and written to responses.

use std::convert::Infallible;

use axum::{
    extract::{FromRequest, FromRequestParts},
    http::{header, request::Parts},
    response::{IntoResponse, Response},
};
use serde::Serialize;

use crate::response::ErrorResponse;

/// A JSON body: read from a request, rejecting a malformed one as invalid input, or written to a response.
#[derive(Debug, FromRequest)]
#[from_request(via(axum::Json), rejection(ErrorResponse))]
pub struct Json<T>(pub T);

/// Whether the caller explicitly requests an `application/json` representation.
pub struct AcceptsJson(pub bool);

impl<T: Serialize> IntoResponse for Json<T> {
    fn into_response(self) -> Response {
        axum::Json(self.0).into_response()
    }
}

impl<S: Sync> FromRequestParts<S> for AcceptsJson {
    type Rejection = Infallible;

    async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Self, Self::Rejection> {
        let accepts_json = parts
            .headers
            .get(header::ACCEPT)
            .and_then(|value| value.to_str().ok())
            .is_some_and(|value| value.trim().eq_ignore_ascii_case("application/json"));

        Ok(Self(accepts_json))
    }
}
