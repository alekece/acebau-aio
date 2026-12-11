//! Files kept on disk, such as the 3MF models of printed pieces: received, read and replaced whole.

use acebau_database::{
    Database, ReadOnlyRepository, Record,
    models::{File, FileId, FileStorage},
    types::FileName,
};
use axum::{
    body::Body,
    extract::State,
    http::{HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, utf8_percent_encode};
use tokio_util::io::ReaderStream;
use utoipa::{
    PartialSchema, ToSchema,
    openapi::{
        ObjectBuilder, RefOr,
        schema::{Schema, Type},
    },
};

use crate::{json::Json, multipart::Multipart, path::Path, response::ErrorResponse};

type FileRecord = Record<File>;

/// The largest file the API receives: 256 MiB.
pub const MAX_FILE_SIZE: usize = 256 * 1024 * 1024;

/// Space in addition to the file for multipart headers, boundaries and other ignored fields.
const MULTIPART_OVERHEAD: usize = 1024 * 1024;

/// The largest multipart request body the API accepts.
pub const MAX_MULTIPART_BODY_SIZE: usize = MAX_FILE_SIZE + MULTIPART_OVERHEAD;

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

/// A multipart form holding one file.
#[derive(ToSchema)]
#[expect(dead_code, reason = "only describes the request body")]
pub struct FileForm {
    /// The file, sent with its name.
    #[schema(value_type = String, content_media_type = "application/octet-stream")]
    file: Vec<u8>,
}

/// A file's content, downloaded with its name.
pub struct FileContent {
    name: FileName,
    content: tokio::fs::File,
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

/// Receives a file, kept with its name.
#[utoipa::path(
    post,
    path = "/api/files",
    tag = "files",
    request_body(content = FileForm, content_type = "multipart/form-data"),
    responses(
        (status = CREATED, description = "The received file", body = FileRecord),
        (status = UNPROCESSABLE_ENTITY, description = "The body is not a multipart form with a `file` field, or the file's name is empty, `.` or `..`, or holds a slash, a backslash or a control character", body = ErrorResponse),
        (status = PAYLOAD_TOO_LARGE, description = "The file is larger than 256 MiB, or the multipart request is larger than 257 MiB", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database or the files directory cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn upload_file(
    State(mut database): State<Database>,
    State(files): State<FileStorage>,
    form: Multipart,
) -> Result<(StatusCode, Json<FileRecord>), ErrorResponse> {
    let upload = form.receive_file(&files).await?;
    let record = files.store(&mut database, upload).await?;

    Ok((StatusCode::CREATED, Json(record)))
}

/// Reads a file's name, size and date added.
#[utoipa::path(
    get,
    path = "/api/files/{id}",
    tag = "files",
    params(("id" = FileId, Path, description = "The file's identifier")),
    responses(
        (status = OK, description = "The file", body = FileRecord),
        (status = NOT_FOUND, description = "No file has this identifier", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn get_file(
    State(mut database): State<Database>,
    Path(id): Path<FileId>,
) -> Result<Json<FileRecord>, ErrorResponse> {
    Ok(Json(ReadOnlyRepository::<File>::fetch_by_id(&mut database, id).await?))
}

/// Downloads a file's content, named as the file.
#[utoipa::path(
    get,
    path = "/api/files/{id}/content",
    tag = "files",
    params(("id" = FileId, Path, description = "The file's identifier")),
    responses(
        (status = OK, description = "The file's content, as an attachment with its name", content_type = "application/octet-stream", body = FileContent),
        (status = NOT_FOUND, description = "No file has this identifier", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database or the files directory cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn download_file(
    State(mut database): State<Database>,
    State(files): State<FileStorage>,
    Path(id): Path<FileId>,
) -> Result<FileContent, ErrorResponse> {
    let (record, content) = files.read(&mut database, id).await?;

    Ok(FileContent {
        name: record.data.name,
        content,
    })
}

/// Replaces a file's content and name with the file sent; every other file stays as it is.
#[utoipa::path(
    put,
    path = "/api/files/{id}/content",
    tag = "files",
    params(("id" = FileId, Path, description = "The file's identifier")),
    request_body(content = FileForm, content_type = "multipart/form-data"),
    responses(
        (status = OK, description = "The file as replaced", body = FileRecord),
        (status = NOT_FOUND, description = "No file has this identifier", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "The body is not a multipart form with a `file` field, or the file's name is empty, `.` or `..`, or holds a slash, a backslash or a control character", body = ErrorResponse),
        (status = PAYLOAD_TOO_LARGE, description = "The file is larger than 256 MiB, or the multipart request is larger than 257 MiB", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database or the files directory cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn replace_file(
    State(mut database): State<Database>,
    State(files): State<FileStorage>,
    Path(id): Path<FileId>,
    form: Multipart,
) -> Result<Json<FileRecord>, ErrorResponse> {
    let upload = form.receive_file(&files).await?;

    Ok(Json(files.replace(&mut database, id, upload).await?))
}

#[cfg(test)]
mod tests {
    use std::fs;

    use axum::{
        body::Body,
        http::{Request, StatusCode, header},
    };
    use serde_json::json;
    use sqlx::PgPool;

    use crate::testing::TestApp;

    /// The start of a 3MF file, which is a ZIP archive, with bytes that are not UTF-8.
    const MODEL: &[u8] = b"PK\x03\x04\x14\x00\x00\x00\x08\x00\xff\xfe3D/3dmodel.model";

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn files_are_downloaded_as_uploaded_and_replaced_one_at_a_time(pool: PgPool) {
        let app = TestApp::new(pool);

        let (status, socle) = app.upload("POST", "/api/files", "ONDRA-SOCLE-M.3mf", MODEL).await;

        assert_eq!(status, StatusCode::CREATED);
        assert_eq!(socle["name"], "ONDRA-SOCLE-M.3mf");
        assert_eq!(socle["size"], MODEL.len().to_string());
        assert!(socle["added_at"].is_string());

        let (_, abat_jour) = app
            .upload("POST", "/api/files", "ONDRA-ABAT-JOUR-M.3mf", b"abat-jour")
            .await;
        let socle_uri = format!("/api/files/{}", socle["id"]);
        let abat_jour_uri = format!("/api/files/{}", abat_jour["id"]);

        let (status, headers, content) = app.download(&format!("{socle_uri}/content")).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(content, MODEL);
        assert_eq!(headers[header::CONTENT_TYPE], "application/octet-stream");
        assert_eq!(
            headers[header::CONTENT_DISPOSITION],
            "attachment; filename=\"ONDRA-SOCLE-M.3mf\"; filename*=UTF-8''ONDRA-SOCLE-M.3mf"
        );

        let (status, replaced) = app
            .upload(
                "PUT",
                &format!("{socle_uri}/content"),
                "Socle corrigé.3mf",
                b"corrected",
            )
            .await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(replaced["id"], socle["id"]);
        assert_eq!(replaced["name"], "Socle corrigé.3mf");
        assert_eq!(replaced["size"], "9");

        let (status, headers, content) = app.download(&format!("{socle_uri}/content")).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(content, b"corrected");
        assert_eq!(
            headers[header::CONTENT_DISPOSITION],
            "attachment; filename=\"Socle corrig_.3mf\"; filename*=UTF-8''Socle%20corrig%C3%A9.3mf"
        );

        let (_, read) = app.get(&socle_uri).await;

        assert_eq!(read, replaced);

        let (_, _, content) = app.download(&format!("{abat_jour_uri}/content")).await;
        let (_, read) = app.get(&abat_jour_uri).await;

        assert_eq!(content, b"abat-jour", "replacing a file never touches another");
        assert_eq!(read, abat_jour);
        assert_eq!(
            fs::read_dir(app.files_directory()).unwrap().count(),
            2,
            "the replaced content is deleted and nothing else is left"
        );
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn missing_files_and_invalid_uploads_are_refused(pool: PgPool) {
        let app = TestApp::new(pool);

        for uri in ["/api/files/1", "/api/files/1/content"] {
            let (status, body) = app.get(uri).await;

            assert_eq!(status, StatusCode::NOT_FOUND, "{uri}");
            assert_eq!(body["code"], "not_found", "{uri}");
        }

        let (status, body) = app.upload("PUT", "/api/files/1/content", "socle.3mf", MODEL).await;

        assert_eq!(status, StatusCode::NOT_FOUND);
        assert_eq!(body["code"], "not_found");

        for name in ["", "..", "socle\t.3mf"] {
            let (status, body) = app.upload("POST", "/api/files", name, MODEL).await;

            assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{name:?}");
            assert_eq!(body["code"], "invalid_input", "{name:?}");
        }

        let (status, body) = app.json("POST", "/api/files", &json!({ "file": "socle" })).await;

        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(body["code"], "invalid_input");
        assert_eq!(
            fs::read_dir(app.files_directory()).unwrap().count(),
            0,
            "nothing refused is left on disk"
        );
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn an_incomplete_replacement_keeps_the_previous_file(pool: PgPool) {
        let app = TestApp::new(pool);
        let (_, file) = app.upload("POST", "/api/files", "socle.3mf", MODEL).await;
        let boundary = "acebau-test-boundary";
        let body = format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; \
             filename=\"replacement.3mf\"\r\n\r\nreplacement without a closing boundary"
        );
        let request = Request::builder()
            .method("PUT")
            .uri(format!("/api/files/{}/content", file["id"]))
            .header(
                header::CONTENT_TYPE,
                format!("multipart/form-data; boundary={boundary}"),
            )
            .body(Body::from(body))
            .unwrap();

        let (status, _, _) = app.send(request).await;
        let (_, _, content) = app.download(&format!("/api/files/{}/content", file["id"])).await;

        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(content, MODEL);
    }
}
