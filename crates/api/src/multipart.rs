//! Files read from multipart form bodies.

use acebau_database::{
    Error as DatabaseError,
    models::{FileStorage, Upload},
    types::FileName,
};
use axum::extract::{FromRequest, Request};

use crate::response::ErrorResponse;

/// A multipart form body; one that is not a multipart form is rejected as invalid input.
pub struct Multipart(axum::extract::Multipart);

impl Multipart {
    /// The form field a file is sent in.
    const FILE_FIELD: &str = "file";

    /// Receives the file sent in the form's `file` field, with its name, into `storage`. Fails as invalid input
    /// when the form has no such field or its name is not a valid file name, and as too large when it exceeds the
    /// route's limit.
    pub async fn receive_file(mut self, storage: &FileStorage) -> Result<Upload, ErrorResponse> {
        while let Some(mut field) = self.0.next_field().await? {
            if field.name() != Some(Self::FILE_FIELD) {
                continue;
            }

            let name = field
                .file_name()
                .ok_or_else(|| ErrorResponse::invalid_input().with_context("the file has no name"))?;

            let mut upload = storage.upload(FileName::new(name).map_err(DatabaseError::from)?)?;

            while let Some(chunk) = field.chunk().await? {
                upload.write(&chunk).await?;
            }

            return Ok(upload);
        }

        Err(ErrorResponse::invalid_input().with_context("the form has no file field"))
    }
}

impl<S: Send + Sync> FromRequest<S> for Multipart {
    type Rejection = ErrorResponse;

    async fn from_request(request: Request, state: &S) -> Result<Self, ErrorResponse> {
        Ok(Self(axum::extract::Multipart::from_request(request, state).await?))
    }
}
