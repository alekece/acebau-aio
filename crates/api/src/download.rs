//! Generated files in the requested representation.

use std::error::Error;

use acebau_database::types::FileName;
use axum::{
    body::{Body, to_bytes},
    http::header,
    response::{IntoResponse, Response},
};
use http_body_util::LengthLimitError;
use tokio::{sync::SemaphorePermit, task::spawn_blocking};

use crate::{
    book::{
        Book,
        BookError::{FormatLimit, Generation},
        BookFormat,
    },
    file::{FileLibrary, FileRepr, FileRepr::Binary},
    json::{Json, JsonFile},
    response::ErrorResponse,
};

pub struct Download {
    repr: FileRepr,
    limit: usize,
}

impl FileLibrary {
    pub fn download(&self, repr: FileRepr) -> Download {
        Download {
            repr,
            limit: self.json_file_limit(),
        }
    }
}

impl Download {
    pub async fn book<F: BookFormat>(
        self,
        name: &str,
        book: Book<impl ExactSizeIterator<Item = Vec<String>> + Send + 'static>,
        permit: SemaphorePermit<'static>,
    ) -> Result<Response, ErrorResponse> {
        let bytes = spawn_blocking(move || {
            let _permit = permit;

            F::encode(book)
        })
        .await
        .map_err(|_| ErrorResponse::unavailable())?
        .map_err(|error| match error {
            FormatLimit => {
                ErrorResponse::invalid_input().with_context("the book exceeds the format's row or text limit")
            }
            Generation => ErrorResponse::unavailable(),
        })?;

        let filename = format!("{name}.{}", F::EXTENSION);

        self.file(&filename, F::MEDIA_TYPE, Body::from(bytes)).await
    }

    pub async fn file(self, filename: &str, media_type: &str, content: Body) -> Result<Response, ErrorResponse> {
        if let Binary = self.repr {
            let disposition = format!("attachment; filename={filename}");

            return Ok((
                [
                    (header::CONTENT_TYPE, media_type),
                    (header::CONTENT_DISPOSITION, &disposition),
                ],
                content,
            )
                .into_response());
        }

        let bytes = to_bytes(content, self.limit).await.map_err(|error| {
            if error.source().is_some_and(|source| source.is::<LengthLimitError>()) {
                ErrorResponse::file_too_large()
            } else {
                ErrorResponse::unavailable()
            }
        })?;

        let name = FileName::new(filename).map_err(|_| ErrorResponse::unavailable())?;

        Ok(Json(JsonFile::empty(name).with_bytes(&bytes)).into_response())
    }
}
