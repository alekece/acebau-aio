//! Generated files in the requested representation.

use std::error::Error;

use acebau_database::types::FileName;
use axum::{
    body::{Body, to_bytes},
    http::{HeaderValue, header},
    response::{IntoResponse, Response},
};
use http_body_util::LengthLimitError;

use super::{FileRepr, FileRepr::Binary};
use crate::{
    json::{Json, JsonFile},
    response::ErrorResponse,
};

pub struct Download {
    pub(super) repr: FileRepr,
    pub(super) limit: usize,
}

impl Download {
    pub async fn file(self, filename: &str, media_type: &str, content: Body) -> Result<Response, ErrorResponse> {
        let mut response = if let Binary = self.repr {
            let disposition = format!("attachment; filename={filename}");

            (
                [
                    (header::CONTENT_TYPE, media_type),
                    (header::CONTENT_DISPOSITION, &disposition),
                ],
                content,
            )
                .into_response()
        } else {
            let bytes = to_bytes(content, self.limit).await.map_err(|error| {
                if error.source().is_some_and(|source| source.is::<LengthLimitError>()) {
                    ErrorResponse::file_too_large()
                } else {
                    ErrorResponse::unavailable()
                }
            })?;

            let name = FileName::new(filename).map_err(|_| ErrorResponse::unavailable())?;

            Json(JsonFile::empty(name).with_bytes(&bytes)).into_response()
        };

        response
            .headers_mut()
            .insert(header::VARY, HeaderValue::from_static("Accept, Accept-Language"));

        Ok(response)
    }
}
