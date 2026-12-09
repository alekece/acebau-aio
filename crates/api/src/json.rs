//! JSON bodies, read from requests and written to responses.

use axum::{
    body::Bytes,
    extract::{FromRequest, Request},
    http::header,
    response::{IntoResponse, Response},
};
use serde::{Serialize, de::DeserializeOwned};

use crate::response::ErrorResponse;

/// A JSON body: read from a request, rejecting a malformed one as invalid input, or written to a response.
#[derive(Debug)]
pub struct Json<T>(pub T);

impl<S, T> FromRequest<S> for Json<T>
where
    S: Send + Sync,
    T: DeserializeOwned,
{
    type Rejection = ErrorResponse;

    async fn from_request(request: Request, state: &S) -> Result<Self, Self::Rejection> {
        let content_type = request
            .headers()
            .get(header::CONTENT_TYPE)
            .and_then(|value| value.to_str().ok())
            .map(|value| value.split(';').next().unwrap_or_default().trim());

        if !content_type.is_some_and(|value| value == "application/json" || value.ends_with("+json")) {
            return Err(ErrorResponse::invalid_input());
        }

        let bytes = Bytes::from_request(request, state)
            .await
            .map_err(|_| ErrorResponse::invalid_input().with_context("the request body could not be read"))?;

        if bytes.iter().find(|byte| !byte.is_ascii_whitespace()) != Some(&b'{') {
            return Err(ErrorResponse::invalid_input());
        }

        let value = serde_json::from_slice(&bytes)
            .map_err(|_| ErrorResponse::invalid_input().with_context("the request body could not be read"))?;

        Ok(Self(value))
    }
}

impl<T: Serialize> IntoResponse for Json<T> {
    fn into_response(self) -> Response {
        axum::Json(self.0).into_response()
    }
}
