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
    pub async fn receive_file(self, storage: &FileStorage) -> Result<Upload, ErrorResponse> {
        self.receive_file_with_limit(storage, crate::routes::files::MAX_FILE_SIZE)
            .await
    }

    async fn receive_file_with_limit(
        mut self,
        storage: &FileStorage,
        max_file_size: usize,
    ) -> Result<Upload, ErrorResponse> {
        let mut upload = None;

        while let Some(mut field) = self.0.next_field().await? {
            let receives_file = field.name() == Some(Self::FILE_FIELD) && upload.is_none();

            if receives_file {
                let name = field
                    .file_name()
                    .ok_or_else(|| ErrorResponse::invalid_input().with_context("the file has no name"))?;

                upload = Some(storage.upload(FileName::new(name).map_err(DatabaseError::from)?)?);
            }

            let mut size: usize = 0;

            while let Some(chunk) = field.chunk().await? {
                if receives_file {
                    size = size
                        .checked_add(chunk.len())
                        .ok_or_else(ErrorResponse::file_too_large)?;

                    if size > max_file_size {
                        return Err(ErrorResponse::file_too_large());
                    }

                    upload
                        .as_mut()
                        .ok_or_else(ErrorResponse::file_too_large)?
                        .write(&chunk)
                        .await?;
                }
            }
        }

        upload.ok_or_else(|| ErrorResponse::invalid_input().with_context("the form has no file field"))
    }
}

impl<S: Send + Sync> FromRequest<S> for Multipart {
    type Rejection = ErrorResponse;

    async fn from_request(request: Request, state: &S) -> Result<Self, ErrorResponse> {
        Ok(Self(axum::extract::Multipart::from_request(request, state).await?))
    }
}

#[cfg(test)]
mod tests {
    use axum::{body::Body, extract::FromRequest, http::Request, response::IntoResponse};
    use tempfile::TempDir;

    use super::*;

    #[tokio::test]
    async fn a_file_at_the_limit_is_accepted_without_counting_multipart_headers() {
        let directory = TempDir::new().unwrap();
        let storage = FileStorage::open(directory.path()).unwrap();
        let at_limit = form(Body::from(multipart_body(b"1234")));
        let multipart = Multipart::from_request(at_limit, &()).await.unwrap();

        assert!(multipart.receive_file_with_limit(&storage, 4).await.is_ok());

        let over_limit = form(Body::from(multipart_body(b"12345")));
        let multipart = Multipart::from_request(over_limit, &()).await.unwrap();

        let response = multipart
            .receive_file_with_limit(&storage, 4)
            .await
            .unwrap_err()
            .into_response();

        assert_eq!(response.status(), axum::http::StatusCode::PAYLOAD_TOO_LARGE);
    }

    fn form(body: Body) -> Request<Body> {
        Request::post("/")
            .header(
                axum::http::header::CONTENT_TYPE,
                "multipart/form-data; boundary=acebau-test-boundary",
            )
            .body(body)
            .unwrap()
    }

    fn multipart_body(content: &[u8]) -> Vec<u8> {
        let mut body = b"--acebau-test-boundary\r\nContent-Disposition: form-data; name=\"file\"; \
                         filename=\"socle.3mf\"\r\n\r\n"
            .to_vec();
        body.extend_from_slice(content);
        body.extend_from_slice(b"\r\n--acebau-test-boundary--\r\n");
        body
    }
}
