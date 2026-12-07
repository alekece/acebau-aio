//! The error every route answers with.
//!
//! Its body is `{"code": code}`: a stable [`ErrorCode`] the web app translates. Debug builds add `"context"`,
//! English sentences that help a developer and never echo input or internal details.

use acebau_database::DatabaseError;
use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde::Serialize;
use utoipa::ToSchema;

/// What went wrong, as a stable name the web app maps to a translated message. Names are frozen: renaming one
/// breaks every client that knows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
    /// The requested route or record does not exist.
    NotFound,
    /// The API cannot serve requests for now; trying again later may work.
    Unavailable,
}

/// A failed request, as the client receives it.
#[derive(Debug, Serialize, ToSchema)]
pub struct ErrorResponse {
    #[serde(skip)]
    status: StatusCode,
    code: ErrorCode,
    /// English details for developers, sent by debug builds only.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    context: Vec<String>,
}

impl ErrorResponse {
    pub fn new(status: StatusCode, code: ErrorCode) -> Self {
        Self {
            status,
            code,
            context: Vec::new(),
        }
    }

    /// Adds an English detail, sent by debug builds only; call it again to add more.
    #[must_use]
    pub fn with_context(mut self, message: impl Into<String>) -> Self {
        if cfg!(debug_assertions) {
            self.context.push(message.into());
        }

        self
    }

    pub fn not_found() -> Self {
        Self::new(StatusCode::NOT_FOUND, ErrorCode::NotFound)
    }

    pub fn unavailable() -> Self {
        Self::new(StatusCode::SERVICE_UNAVAILABLE, ErrorCode::Unavailable)
    }
}

impl IntoResponse for ErrorResponse {
    fn into_response(self) -> Response {
        (self.status, Json(self)).into_response()
    }
}

impl From<DatabaseError> for ErrorResponse {
    fn from(error: DatabaseError) -> Self {
        tracing::error!(%error, "database operation failed");

        Self::unavailable().with_context("the database did not answer")
    }
}
