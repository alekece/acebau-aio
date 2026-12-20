//! File uploads and the representation requested for a download.

use std::convert::Infallible;

use axum::{
    body::to_bytes,
    extract::{FromRef, FromRequest, FromRequestParts, Request},
    http::{header, request::Parts},
};
use http_body_util::LengthLimitError;
use utoipa::ToSchema;

use crate::{files::Files, json::JsonFile, request::multipart::Multipart, response::ErrorResponse};

/// A multipart form holding one file.
#[derive(ToSchema)]
#[expect(dead_code, reason = "only describes the request body")]
pub struct FileForm {
    /// The file, sent with its name.
    #[schema(value_type = String, content_media_type = "application/octet-stream")]
    file: Vec<u8>,
}

/// The formats in which the API accepts file uploads.
pub enum FileUpload {
    Multipart(Multipart),
    Json(JsonFile),
}

/// The download representation requested by the caller.
pub enum FileRepr {
    Binary,
    Json,
}

impl<S: Send + Sync> FromRequest<S> for FileUpload
where
    Files: FromRef<S>,
{
    type Rejection = ErrorResponse;

    async fn from_request(request: Request, state: &S) -> Result<Self, ErrorResponse> {
        let is_json = request
            .headers()
            .get(header::CONTENT_TYPE)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.split(';').next())
            .is_some_and(|media_type| media_type.trim().eq_ignore_ascii_case("application/json"));

        if is_json {
            JsonFile::from_request(request, state).await.map(Self::Json)
        } else {
            Multipart::from_request(request, state).await.map(Self::Multipart)
        }
    }
}

impl<S: Sync> FromRequestParts<S> for FileRepr {
    type Rejection = Infallible;

    async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Self, Self::Rejection> {
        let accepts_json = parts
            .headers
            .get(header::ACCEPT)
            .and_then(|value| value.to_str().ok())
            .is_some_and(|value| value.trim().eq_ignore_ascii_case("application/json"));

        Ok(if accepts_json { Self::Json } else { Self::Binary })
    }
}

impl<S: Send + Sync> FromRequest<S> for JsonFile
where
    Files: FromRef<S>,
{
    type Rejection = ErrorResponse;

    async fn from_request(request: Request, state: &S) -> Result<Self, ErrorResponse> {
        let files = Files::from_ref(state);
        // Allow space for the name and JSON framing in addition to the encoded bytes.
        let limit = base64::encoded_len(files.max_file_bytes(), true)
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
