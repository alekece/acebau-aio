//! JSON bodies, read from requests and written to responses.

use axum::{
    extract::{FromRequest, Request},
    response::{IntoResponse, Response},
};
use serde::{Serialize, de::DeserializeOwned};
use serde_json::Value;

use crate::response::ErrorResponse;

/// A JSON body: read from a request, rejecting a malformed one as invalid input, or written to a response.
#[derive(Debug, FromRequest)]
#[from_request(via(axum::Json), rejection(ErrorResponse))]
pub struct Json<T>(pub T);

impl<T: Serialize> IntoResponse for Json<T> {
    fn into_response(self) -> Response {
        axum::Json(self.0).into_response()
    }
}

/// A JSON object body, read as `T`.
#[derive(Debug)]
pub struct JsonObject<T>(pub T);

impl<T, S> FromRequest<S> for JsonObject<T>
where
    T: DeserializeOwned,
    S: Send + Sync,
{
    type Rejection = ErrorResponse;

    async fn from_request(request: Request, state: &S) -> Result<Self, Self::Rejection> {
        let axum::Json(value) = axum::Json::<Value>::from_request(request, state)
            .await
            .map_err(ErrorResponse::from)?;
        let Value::Object(object) = value else {
            return Err(ErrorResponse::invalid_input().with_context("the request body is not an object"));
        };
        let body = serde_json::from_value(Value::Object(object))
            .map_err(|_| ErrorResponse::invalid_input().with_context("the request body could not be read"))?;

        Ok(Self(body))
    }
}
