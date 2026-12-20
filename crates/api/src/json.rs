//! JSON bodies, read from requests and written to responses.

use acebau_database::types::FileName;
use axum::{
    extract::FromRequest,
    response::{IntoResponse, Response},
};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use serde::Serialize;

use crate::response::ErrorResponse;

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
    /// A named file with its content encoded in base64.
    pub fn from_bytes(name: FileName, bytes: &[u8]) -> Self {
        Self {
            name,
            content: STANDARD.encode(bytes),
        }
    }

    /// The file's name and decoded bytes. Fails when the content is not valid base64.
    pub fn into_bytes(self) -> Result<(FileName, Vec<u8>), ErrorResponse> {
        let bytes = STANDARD
            .decode(self.content)
            .map_err(|_| ErrorResponse::invalid_input().with_context("the file content is not base64"))?;

        Ok((self.name, bytes))
    }
}
