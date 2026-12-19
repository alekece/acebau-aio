//! Files read from multipart form bodies.

use acebau_database::{Error as DatabaseError, types::FileName};
use acebau_storage::{Storage, Upload};
use acebau_unit::{DataSize, Decimal};
use axum::{
    body::Body,
    extract::{FromRequest, Request},
};
use http_body_util::Limited;

use crate::response::ErrorResponse;

/// Room in a form, beyond its file, for multipart headers, boundaries and other fields: 1 MiB.
const FORM_OVERHEAD: usize = 1024 * 1024;

/// A multipart form body, read once a route says how.
pub struct Multipart(Request);

/// How a multipart form is read.
#[derive(Debug, Clone, Copy)]
pub struct MultipartOptions {
    /// The largest file the form may hold.
    pub limit: DataSize,
}

/// A received file with its name.
#[derive(Debug)]
pub struct ReceivedFile {
    pub name: FileName,
    pub content: Upload,
}

impl MultipartOptions {
    /// The largest whole number of bytes accepted for a file.
    pub fn max_file_bytes(self) -> usize {
        self.limit
            .canonicalize()
            .ok()
            .and_then(|limit| usize::try_from(limit.value().trunc()).ok())
            .unwrap_or(usize::MAX)
    }
}

impl Multipart {
    /// The form field a file is sent in.
    const FILE_FIELD: &str = "file";

    /// Receives the file sent in the form's `file` field, with its name, into `storage`. Fails as invalid input
    /// when the body is not a complete multipart form with such a field or its name is not a valid file name, and
    /// as too large when the file exceeds the options' limit or the rest of the form takes more than 1 MiB.
    pub async fn receive(self, storage: &Storage, options: MultipartOptions) -> Result<ReceivedFile, ErrorResponse> {
        let body_limit = options.max_file_bytes().saturating_add(FORM_OVERHEAD);

        let request = self.0.map(|body| Body::new(Limited::new(body, body_limit)));
        let mut form = axum::extract::Multipart::from_request(request, &()).await?;
        let mut received = None;

        while let Some(mut field) = form.next_field().await? {
            let receives_file = field.name() == Some(Self::FILE_FIELD) && received.is_none();

            if !receives_file {
                while field.chunk().await?.is_some() {}

                continue;
            }

            let name = field
                .file_name()
                .ok_or_else(|| ErrorResponse::invalid_input().with_context("the file has no name"))?;

            let name = FileName::new(name).map_err(DatabaseError::from)?;
            let mut content = storage.upload()?;

            while let Some(chunk) = field.chunk().await? {
                let size = content.size().saturating_add(chunk.len() as u64);

                if DataSize::from_bytes(Decimal::from(size)) > options.limit {
                    return Err(ErrorResponse::file_too_large());
                }

                content.write(&chunk).await?;
            }

            received = Some(ReceivedFile { name, content });
        }

        received.ok_or_else(|| ErrorResponse::invalid_input().with_context("the form has no file field"))
    }
}

impl<S: Send + Sync> FromRequest<S> for Multipart {
    type Rejection = ErrorResponse;

    async fn from_request(request: Request, _state: &S) -> Result<Self, ErrorResponse> {
        Ok(Self(request))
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
        let storage = Storage::open(directory.path()).unwrap();
        let options = MultipartOptions {
            limit: DataSize::from_bytes(4),
        };
        let at_limit = form(Body::from(multipart_body(b"1234")));
        let multipart = Multipart::from_request(at_limit, &()).await.unwrap();

        assert!(multipart.receive(&storage, options).await.is_ok());

        let over_limit = form(Body::from(multipart_body(b"12345")));
        let multipart = Multipart::from_request(over_limit, &()).await.unwrap();

        let response = multipart.receive(&storage, options).await.unwrap_err().into_response();

        assert_eq!(response.status(), axum::http::StatusCode::PAYLOAD_TOO_LARGE);
    }

    #[tokio::test]
    async fn only_the_first_named_file_field_is_received() {
        let directory = TempDir::new().unwrap();
        let storage = Storage::open(directory.path()).unwrap();
        let options = MultipartOptions {
            limit: DataSize::from_bytes(4),
        };
        let body = b"--acebau-test-boundary\r\nContent-Disposition: form-data; name=\"note\"\r\n\r\n\
                     a note larger than the file limit\r\n\
                     --acebau-test-boundary\r\nContent-Disposition: form-data; name=\"file\"; \
                     filename=\"socle.3mf\"\r\n\r\n123\r\n\
                     --acebau-test-boundary\r\nContent-Disposition: form-data; name=\"file\"; \
                     filename=\"pied.3mf\"\r\n\r\n12345\r\n--acebau-test-boundary--\r\n";
        let multipart = Multipart::from_request(form(Body::from(&body[..])), &()).await.unwrap();

        let received = multipart.receive(&storage, options).await.unwrap();

        assert_eq!(received.name.as_str(), "socle.3mf");
        assert_eq!(received.content.size(), 3);

        let nameless = b"--acebau-test-boundary\r\nContent-Disposition: form-data; name=\"file\"\r\n\r\n\
                         123\r\n--acebau-test-boundary--\r\n";
        let multipart = Multipart::from_request(form(Body::from(&nameless[..])), &())
            .await
            .unwrap();

        let response = multipart.receive(&storage, options).await.unwrap_err().into_response();

        assert_eq!(response.status(), axum::http::StatusCode::UNPROCESSABLE_ENTITY);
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
