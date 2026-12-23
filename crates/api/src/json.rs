//! JSON bodies, read from requests and written to responses.

use acebau_database::types::FileName;
use axum::{
    body::to_bytes,
    extract::{FromRef, FromRequest, Request},
    response::{IntoResponse, Response},
};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use http_body_util::LengthLimitError;
use serde::{Serialize, de::DeserializeOwned};

use crate::{file::FileLibrary, response::ErrorResponse};

/// A JSON body: read from a request, rejecting a malformed one as invalid input, or written to a response.
#[derive(Debug, FromRequest)]
#[from_request(via(axum::Json), rejection(ErrorResponse))]
pub struct Json<T>(pub T);

/// A file's name and base64-encoded content.
#[derive(serde::Deserialize, serde::Serialize, utoipa::ToSchema)]
pub struct JsonFile {
    name: FileName,
    #[schema(content_encoding = "base64", content_media_type = "application/octet-stream")]
    content: String,
}

impl<T: Serialize> IntoResponse for Json<T> {
    fn into_response(self) -> Response {
        axum::Json(self.0).into_response()
    }
}

impl JsonFile {
    /// A named file with empty content.
    pub fn empty(name: FileName) -> Self {
        Self {
            name,
            content: String::new(),
        }
    }

    /// Replaces the file's content with these bytes, encoded in base64.
    #[must_use]
    pub fn with_bytes(mut self, bytes: &[u8]) -> Self {
        self.content = STANDARD.encode(bytes);

        self
    }

    /// The file's name and decoded bytes. Fails when the content is not valid base64.
    pub fn into_bytes(self) -> Result<(FileName, Vec<u8>), ErrorResponse> {
        let bytes = STANDARD
            .decode(self.content)
            .map_err(|_| ErrorResponse::invalid_input().with_context("the file content is not base64"))?;

        Ok((self.name, bytes))
    }
}

impl<S: Send + Sync> FromRequest<S> for JsonFile
where
    FileLibrary: FromRef<S>,
{
    type Rejection = ErrorResponse;

    async fn from_request(request: Request, state: &S) -> Result<Self, ErrorResponse> {
        Self::read(request, FileLibrary::from_ref(state).file_limit()).await
    }
}

impl JsonFile {
    /// Reads a JSON payload containing one named upload, within its encoded size limit.
    pub async fn read<T: DeserializeOwned>(request: Request, max_bytes: usize) -> Result<T, ErrorResponse> {
        // Allow space for the name and JSON framing in addition to the encoded bytes.
        let limit = base64::encoded_len(max_bytes, true)
            .unwrap_or(usize::MAX)
            .saturating_add(1024 * 1024);

        let body = to_bytes(request.into_body(), limit).await.map_err(|error| {
            if std::error::Error::source(&error).is_some_and(|source| source.is::<LengthLimitError>()) {
                ErrorResponse::file_too_large()
            } else {
                ErrorResponse::invalid_input().with_context("the request body could not be read")
            }
        })?;

        serde_json::from_slice(&body)
            .map_err(|_| ErrorResponse::invalid_input().with_context("the request body is not a JSON file"))
    }
}
