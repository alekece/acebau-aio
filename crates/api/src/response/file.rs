//! Named file downloads as binary attachments or JSON.

use acebau_database::types::FileName;
use axum::{
    body::Body,
    http::{HeaderValue, header},
    response::{IntoResponse, Response},
};
use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, utf8_percent_encode};
use tokio::io::AsyncReadExt;
use tokio_util::io::ReaderStream;
use utoipa::{
    PartialSchema, ToSchema,
    openapi::{
        ObjectBuilder, RefOr,
        schema::{Schema, Type},
    },
};

use crate::{
    json::{Json, JsonFile},
    request::file::FileRepr,
    response::ErrorResponse,
};

/// The characters a file name keeps unencoded in a `filename*` parameter: RFC 8187's `attr-char`.
const ATTR_CHAR_ESCAPES: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'!')
    .remove(b'#')
    .remove(b'$')
    .remove(b'&')
    .remove(b'+')
    .remove(b'-')
    .remove(b'.')
    .remove(b'^')
    .remove(b'_')
    .remove(b'`')
    .remove(b'|')
    .remove(b'~');

/// A file's content, downloaded with its name.
pub struct FileContent {
    name: FileName,
    content: tokio::fs::File,
}

/// A named file to download in the requested representation.
pub enum FileResponse {
    Binary(FileContent),
    Json(JsonFile),
}

impl FileContent {
    /// The `Content-Disposition` header downloading the content under its name: as is for clients that read UTF-8,
    /// with every character outside printable ASCII, quote and backslash replaced by `_` for the others.
    fn content_disposition(&self) -> HeaderValue {
        let name = self.name.as_str();

        let fallback: String = name
            .chars()
            .map(|character| match character {
                ' '..='~' if character != '"' && character != '\\' => character,
                _ => '_',
            })
            .collect();

        let encoded = utf8_percent_encode(name, ATTR_CHAR_ESCAPES);

        HeaderValue::try_from(format!(
            "attachment; filename=\"{fallback}\"; filename*=UTF-8''{encoded}"
        ))
        .unwrap_or(HeaderValue::from_static("attachment"))
    }

    /// Reads a stored file for a JSON response, up to the API's configured size limit.
    async fn into_json(self, limit: usize) -> Result<JsonFile, ErrorResponse> {
        let mut content = Vec::new();

        self.content
            .take((limit as u64).saturating_add(1))
            .read_to_end(&mut content)
            .await
            .map_err(acebau_storage::Error::from)?;

        if content.len() > limit {
            return Err(ErrorResponse::file_too_large());
        }

        Ok(JsonFile::from_bytes(self.name, &content))
    }
}

/// Described as binary content of any type.
impl PartialSchema for FileContent {
    fn schema() -> RefOr<Schema> {
        ObjectBuilder::new()
            .schema_type(Type::String)
            .content_media_type("application/octet-stream")
            .into()
    }
}

impl ToSchema for FileContent {}

impl IntoResponse for FileContent {
    fn into_response(self) -> Response {
        let headers = [
            (
                header::CONTENT_TYPE,
                HeaderValue::from_static("application/octet-stream"),
            ),
            (header::CONTENT_DISPOSITION, self.content_disposition()),
        ];

        (headers, Body::from_stream(ReaderStream::new(self.content))).into_response()
    }
}

impl FileResponse {
    /// Prepares the file for download. For JSON, fails if the file exceeds the size limit or cannot be read.
    pub async fn from_file(
        name: FileName,
        content: tokio::fs::File,
        repr: FileRepr,
        max_file_bytes: usize,
    ) -> Result<Self, ErrorResponse> {
        let file = FileContent { name, content };

        match repr {
            FileRepr::Binary => Ok(Self::Binary(file)),
            FileRepr::Json => file.into_json(max_file_bytes).await.map(Self::Json),
        }
    }
}

impl IntoResponse for FileResponse {
    fn into_response(self) -> Response {
        let mut response = match self {
            Self::Binary(file) => file.into_response(),
            Self::Json(file) => Json(file).into_response(),
        };

        response
            .headers_mut()
            .insert(header::VARY, HeaderValue::from_static("Accept"));

        response
    }
}
