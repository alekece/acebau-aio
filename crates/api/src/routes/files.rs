//! The file library: immutable uploads, their editable metadata and the entities using them.

use acebau_database::{
    Connection, Database, IsolationLevel, Record,
    models::{File, FileField, FileId, FilePatch, FileType},
    types::FileName,
    views::{FileUse, FileUseFilter},
};
use axum::{
    body::{Body, to_bytes},
    extract::{FromRequest, Request, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use http_body_util::LengthLimitError;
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
    files::{FileDetail, Files, LibraryEntry},
    json::Json,
    multipart::{Multipart, ReceivedFile},
    path::Path,
    query::Query,
    response::ErrorResponse,
};

type FileRecord = Record<File>;

#[derive(serde::Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ImportQuery {
    /// Classification supplied by the importing field; otherwise inferred from the name.
    file_type: Option<FileType>,
}

#[derive(serde::Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub struct LibraryQuery {
    /// Limits the listing to available files whose format fits this field.
    field: Option<FileField>,
}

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

/// A file's name and base64-encoded content.
#[derive(serde::Deserialize, serde::Serialize, ToSchema)]
struct JsonFile {
    name: FileName,
    #[schema(content_encoding = "base64", content_media_type = "application/octet-stream")]
    content: String,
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

impl JsonFile {
    /// Receives a named file from JSON. Fails for a malformed payload, invalid base64, or a file over the size limit.
    async fn receive(request: Request, files: &Files) -> Result<ReceivedFile, ErrorResponse> {
        let file: Self = {
            let body = to_bytes(request.into_body(), files.json_file_body_limit())
                .await
                .map_err(|error| {
                    if std::error::Error::source(&error).is_some_and(|source| source.is::<LengthLimitError>()) {
                        ErrorResponse::file_too_large()
                    } else {
                        ErrorResponse::invalid_input().with_context("the request body could not be read")
                    }
                })?;

            serde_json::from_slice(&body)
                .map_err(|_| ErrorResponse::invalid_input().with_context("the request body is not a JSON file"))?
        };

        let content = STANDARD
            .decode(file.content)
            .map_err(|_| ErrorResponse::invalid_input().with_context("the file content is not base64"))?;

        files.receive_bytes(file.name, &content).await
    }

    /// Reads a stored file for a JSON response, up to the API's configured size limit.
    async fn from_file(file: FileContent, limit: usize) -> Result<Self, ErrorResponse> {
        let mut content = Vec::new();

        file.content
            .take((limit as u64).saturating_add(1))
            .read_to_end(&mut content)
            .await
            .map_err(acebau_storage::Error::from)?;

        if content.len() > limit {
            return Err(ErrorResponse::file_too_large());
        }

        Ok(Self {
            name: file.name,
            content: STANDARD.encode(content),
        })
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
    params(ImportQuery),
    request_body(content((FileForm = "multipart/form-data"), (JsonFile = "application/json"))),
    responses(
        (status = CREATED, description = "The received file", body = FileRecord),
        (status = UNPROCESSABLE_ENTITY, description = "Invalid classification or file name, missing file field, or invalid JSON file content", body = ErrorResponse),
        (status = PAYLOAD_TOO_LARGE, description = "The file is larger than the configured maximum file size, 256 MiB by default, or the whole form is larger than that size plus 1 MiB", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database or the storage cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn upload_file(
    State(mut files): State<Files>,
    Query(query): Query<ImportQuery>,
    request: Request,
) -> Result<(StatusCode, Json<FileRecord>), ErrorResponse> {
    let is_json = request
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.split(';').next())
        .is_some_and(|media_type| media_type.trim().eq_ignore_ascii_case("application/json"));

    let file = if is_json {
        JsonFile::receive(request, &files).await?
    } else {
        files.receive(Multipart::from_request(request, &()).await?).await?
    };

    Ok((StatusCode::CREATED, Json(files.create(file, query.file_type).await?)))
}

/// Reads the library metadata and content availability of a file.
#[utoipa::path(
    get,
    path = "/api/files/{file_id}",
    tag = "files",
    params(("file_id" = FileId, Path, description = "The file's identifier")),
    responses(
        (status = OK, description = "The file", body = FileDetail),
        (status = NOT_FOUND, description = "No file has this identifier", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database or storage cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn get_file(
    State(mut files): State<Files>,
    Path(file_id): Path<FileId>,
) -> Result<Json<FileDetail>, ErrorResponse> {
    Ok(Json(files.get(file_id).await?))
}

/// Downloads a file with its name. An `Accept: application/json` request receives the content as base64.
#[utoipa::path(
    get,
    path = "/api/files/{file_id}/content",
    tag = "files",
    params(("file_id" = FileId, Path, description = "The file's identifier")),
    responses(
        (status = OK, description = "The file's name and content", content((FileContent = "application/octet-stream"), (JsonFile = "application/json"))),
        (status = PAYLOAD_TOO_LARGE, description = "The file exceeds the configured maximum file size for a JSON response", body = ErrorResponse),
        (status = NOT_FOUND, description = "No file has this identifier", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database or the storage cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn download_file(
    State(mut files): State<Files>,
    Path(file_id): Path<FileId>,
    headers: HeaderMap,
) -> Result<Response, ErrorResponse> {
    let (file, content) = files.read(file_id).await?;
    let file = FileContent {
        name: file.data.name,
        content,
    };
    let wants_json = headers
        .get(header::ACCEPT)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| value.trim().eq_ignore_ascii_case("application/json"));

    let mut response = if wants_json {
        Json(JsonFile::from_file(file, files.max_file_bytes()).await?).into_response()
    } else {
        file.into_response()
    };

    response
        .headers_mut()
        .insert(header::VARY, HeaderValue::from_static("Accept"));

    Ok(response)
}

/// Changes a file's name or library classification, leaving its contents unchanged.
#[utoipa::path(
    patch,
    path = "/api/files/{file_id}",
    tag = "files",
    params(("file_id" = FileId, Path, description = "The file's identifier")),
    request_body = FilePatch,
    responses(
        (status = OK, description = "The updated metadata", body = FileRecord),
        (status = NOT_FOUND, description = "No file has this identifier or its content is missing", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "Invalid metadata", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database or the storage cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn patch_file(
    State(mut files): State<Files>,
    Path(file_id): Path<FileId>,
    Json(patch): Json<FilePatch>,
) -> Result<Json<FileRecord>, ErrorResponse> {
    Ok(Json(files.patch(file_id, patch).await?))
}

/// Deletes a library file and detaches it from every entity using it.
#[utoipa::path(delete, path = "/api/files/{file_id}", tag = "files",
    params(("file_id" = FileId, Path, description = "The file's identifier")),
    responses((status = NO_CONTENT, description = "File deleted"),
    (status = NOT_FOUND, description = "No file has this identifier", body = ErrorResponse),
    (status = SERVICE_UNAVAILABLE, description = "The database or storage cannot be reached", body = ErrorResponse)))]
pub async fn delete_file(State(mut files): State<Files>, Path(id): Path<FileId>) -> Result<StatusCode, ErrorResponse> {
    files.delete(id).await?;

    Ok(StatusCode::NO_CONTENT)
}

/// Lists the files with the number of records that hold each file, by name.
#[utoipa::path(
    get,
    path = "/api/files",
    tag = "files",
    params(LibraryQuery),
    responses(
        (status = OK, description = "Library files, their use counts and content status, by name", body = Vec<LibraryEntry>),
        (status = UNPROCESSABLE_ENTITY, description = "Unknown field", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn list_files(
    State(mut files): State<Files>,
    Query(query): Query<LibraryQuery>,
) -> Result<Json<Vec<LibraryEntry>>, ErrorResponse> {
    Ok(Json(files.list(query.field).await?))
}

/// Lists the records that hold a file and what each record uses it as.
#[utoipa::path(
    get,
    path = "/api/files/{file_id}/uses",
    tag = "files",
    params(("file_id" = FileId, Path, description = "The file's identifier")),
    responses(
        (status = OK, description = "The purposes for which records hold the file", body = Vec<FileUse>),
        (status = NOT_FOUND, description = "No file has this identifier", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn list_file_uses(
    State(mut database): State<Database>,
    Path(file_id): Path<FileId>,
) -> Result<Json<Vec<FileUse>>, ErrorResponse> {
    let mut transaction = database.begin_with(IsolationLevel::RepeatableRead).await?;

    transaction.repository::<File>().ensure_exists(file_id).await?;

    let filter = FileUseFilter { file_id: Some(file_id) };
    let uses = transaction.view::<FileUse>().find(filter).await?;

    transaction.commit().await?;

    Ok(Json(uses))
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
    async fn a_json_file_can_be_uploaded_and_read_as_json_or_bytes(pool: PgPool) {
        use base64::{Engine as _, engine::general_purpose::STANDARD};

        let app = TestApp::new(pool);
        let payload = json!({"name": "Socle.3mf", "content": STANDARD.encode(MODEL)});

        let (status, uploaded) = app.json("POST", "/api/files", &payload).await;

        assert_eq!(status, StatusCode::CREATED);
        assert_eq!(uploaded["name"], "Socle.3mf");
        assert_eq!(uploaded["size"], MODEL.len().to_string());

        let uri = format!("/api/files/{}/content", uploaded["id"]);

        let (status, headers, json_file) = app
            .send_json(
                Request::get(&uri)
                    .header(header::ACCEPT, "application/json")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(json_file, payload);
        assert_eq!(headers[header::VARY], "Accept");

        let (status, headers, bytes) = app.send(Request::get(&uri).body(Body::empty()).unwrap()).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(headers[header::CONTENT_TYPE], "application/octet-stream");
        assert_eq!(bytes, MODEL);
    }

    #[tokio::test]
    async fn a_json_file_with_invalid_content_or_exceeding_the_limit_is_rejected() {
        use base64::{Engine as _, engine::general_purpose::STANDARD};

        let app = TestApp::without_database();

        let (status, invalid) = app
            .json("POST", "/api/files", &json!({"name": "Socle.3mf", "content": "*"}))
            .await;

        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(invalid["code"], "invalid_input");

        let oversized = json!({"name": "Socle.3mf", "content": STANDARD.encode([0; 1025])});
        let (status, error) = app.json("POST", "/api/files", &oversized).await;

        assert_eq!(status, StatusCode::PAYLOAD_TOO_LARGE);
        assert_eq!(error["code"], "file_too_large");
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn renaming_and_classifying_a_file_preserves_its_content(pool: PgPool) {
        let app = TestApp::new(pool);

        let (status, socle) = app.upload("POST", "/api/files", "ORBIT-SOCLE-M.3mf", MODEL).await;

        assert_eq!(status, StatusCode::CREATED);
        assert_eq!(socle["name"], "ORBIT-SOCLE-M.3mf");
        assert_eq!(socle["file_type"], "model");
        assert_eq!(socle["size"], MODEL.len().to_string());
        assert!(socle["added_at"].is_string());

        let (_, abat_jour) = app
            .upload("POST", "/api/files", "ORBIT-ABAT-JOUR-M.3mf", b"abat-jour")
            .await;
        let socle_uri = format!("/api/files/{}", socle["id"]);
        let abat_jour_uri = format!("/api/files/{}", abat_jour["id"]);

        let (status, headers, content) = app
            .send(
                Request::get(format!("{socle_uri}/content"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(content, MODEL);
        assert_eq!(headers[header::CONTENT_TYPE], "application/octet-stream");
        assert_eq!(
            headers[header::CONTENT_DISPOSITION],
            "attachment; filename=\"ORBIT-SOCLE-M.3mf\"; filename*=UTF-8''ORBIT-SOCLE-M.3mf"
        );

        let (status, replaced) = app
            .json(
                "PATCH",
                &socle_uri,
                &json!({"name":"Socle corrigé.3mf","file_type":"file"}),
            )
            .await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(replaced["id"], socle["id"]);
        assert_eq!(replaced["name"], "Socle corrigé.3mf");
        assert_eq!(replaced["size"], socle["size"]);
        assert_eq!(replaced["added_at"], socle["added_at"]);
        assert_eq!(replaced["file_type"], "file");

        let (status, headers, content) = app
            .send(
                Request::get(format!("{socle_uri}/content"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(content, MODEL);
        assert_eq!(
            headers[header::CONTENT_DISPOSITION],
            "attachment; filename=\"Socle corrig_.3mf\"; filename*=UTF-8''Socle%20corrig%C3%A9.3mf"
        );

        let (_, read) = app.get(&socle_uri).await;

        assert_eq!(read["missing_content"], false);
        assert_eq!(read["name"], replaced["name"]);

        let (_, _, content) = app
            .send(
                Request::get(format!("{abat_jour_uri}/content"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await;

        let (_, read) = app.get(&abat_jour_uri).await;

        assert_eq!(content, b"abat-jour", "replacing a file never touches another");
        assert_eq!(read["name"], abat_jour["name"]);
        assert_eq!(
            fs::read_dir(app.storage_dir()).unwrap().count(),
            2,
            "metadata edits do not create new content"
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

        let (status, _) = app.upload("PUT", "/api/files/1/content", "socle.3mf", MODEL).await;

        assert_eq!(status, StatusCode::METHOD_NOT_ALLOWED);

        for name in ["", "..", "socle\t.3mf"] {
            let (status, body) = app.upload("POST", "/api/files", name, MODEL).await;

            assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{name:?}");
            assert_eq!(body["code"], "invalid_input", "{name:?}");
        }

        let (status, body) = app.upload("POST", "/api/files", "socle.3mf", &[0; 1025]).await;

        assert_eq!(
            status,
            StatusCode::PAYLOAD_TOO_LARGE,
            "larger than the configured maximum"
        );
        assert_eq!(body["code"], "file_too_large");

        let (status, body) = app.json("POST", "/api/files", &json!({ "file": "socle" })).await;

        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(body["code"], "invalid_input");
        assert_eq!(
            fs::read_dir(app.storage_dir()).unwrap().count(),
            0,
            "nothing refused is left on disk"
        );
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn an_incomplete_upload_keeps_the_previous_file(pool: PgPool) {
        let app = TestApp::new(pool);
        let (_, file) = app.upload("POST", "/api/files", "socle.3mf", MODEL).await;
        let boundary = "acebau-test-boundary";
        let body = format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; \
             filename=\"replacement.3mf\"\r\n\r\nreplacement\r\n--{boundary}"
        );

        let request = Request::builder()
            .method("POST")
            .uri("/api/files")
            .header(
                header::CONTENT_TYPE,
                format!("multipart/form-data; boundary={boundary}"),
            )
            .body(Body::from(body))
            .unwrap();

        let (status, _, _) = app.send(request).await;

        let (_, _, content) = app
            .send(
                Request::get(format!("/api/files/{}/content", file["id"]))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await;

        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(content, MODEL);
        assert_eq!(app.get("/api/files").await.1.as_array().unwrap().len(), 1);
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn the_library_marks_duplicates_and_missing_content_and_can_delete_both(pool: PgPool) {
        let app = TestApp::new(pool.clone());
        let first = app.upload_file("a.png", b"one").await;
        let second = app.upload_file("b.txt", b"one").await;
        let (_, other) = app.upload("POST", "/api/files?file_type=image", "c.bin", b"two").await;

        assert_eq!(other["file_type"], "image");

        sqlx::query("UPDATE files SET content_hash = NULL WHERE id = $1")
            .bind(first.as_i64().unwrap())
            .execute(&pool)
            .await
            .unwrap();

        let (_, files) = app.get("/api/files").await;

        assert_eq!(
            [&files[0]["duplicate"], &files[1]["duplicate"], &files[2]["duplicate"]],
            [&json!(true), &json!(true), &json!(false)]
        );

        let key: String = sqlx::query_scalar("SELECT storage_key FROM files WHERE id=$1")
            .bind(first.as_i64().unwrap())
            .fetch_one(&pool)
            .await
            .unwrap();

        fs::remove_file(app.storage_dir().join(key)).unwrap();

        let uri = format!("/api/files/{first}");
        let (_, detail) = app.get(&uri).await;

        assert_eq!(detail["missing_content"], true);
        assert_eq!(
            app.json("PATCH", &uri, &json!({"name":"renamed"})).await.0,
            StatusCode::NOT_FOUND
        );

        let (_, files) = app.get("/api/files").await;

        assert_eq!(files[0]["missing_content"], true);
        assert_eq!(files[1]["duplicate"], false);
        assert_eq!(app.delete(&uri).await.0, StatusCode::NO_CONTENT);
        assert_eq!(app.get(&uri).await.0, StatusCode::NOT_FOUND);
        assert_eq!(
            app.delete(&format!("/api/files/{second}")).await.0,
            StatusCode::NO_CONTENT
        );
        assert_eq!(fs::read_dir(app.storage_dir()).unwrap().count(), 1);
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn legacy_copies_keep_shared_content_until_their_last_entry_is_deleted(pool: PgPool) {
        let app = TestApp::new(pool.clone());
        let original = app.upload_file("old.3mf", MODEL).await;

        let copy: i64 = sqlx::query_scalar(
            "INSERT INTO files (name, size, added_at, storage_key)
            SELECT name, size, added_at, storage_key FROM files WHERE id = $1 RETURNING id",
        )
        .bind(original.as_i64().unwrap())
        .fetch_one(&pool)
        .await
        .unwrap();

        assert_eq!(
            app.delete(&format!("/api/files/{original}")).await.0,
            StatusCode::NO_CONTENT
        );
        assert_eq!(
            app.send(
                Request::get(format!("/api/files/{copy}/content"))
                    .body(Body::empty())
                    .unwrap()
            )
            .await
            .2,
            MODEL
        );
        assert_eq!(
            app.delete(&format!("/api/files/{copy}")).await.0,
            StatusCode::NO_CONTENT
        );
        assert_eq!(fs::read_dir(app.storage_dir()).unwrap().count(), 0);
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn an_interrupted_deletion_leaves_a_marked_entry_that_can_only_be_deleted(pool: PgPool) {
        let app = TestApp::new(pool.clone());
        let model = app.upload_file("model.3mf", MODEL).await;
        let uri = format!("/api/files/{model}");

        let piece = app
            .create("/api/printed-pieces", &json!({"reference":"Original","file_id":model}))
            .await;

        sqlx::raw_sql(
            "CREATE TABLE deletion_guard (file_id bigint REFERENCES files);
            INSERT INTO deletion_guard SELECT id FROM files",
        )
        .execute(&pool)
        .await
        .unwrap();

        assert_ne!(app.delete(&uri).await.0, StatusCode::NO_CONTENT);
        assert_eq!(app.get(&uri).await.1["missing_content"], true);
        assert_eq!(
            app.send(Request::get(format!("{uri}/content")).body(Body::empty()).unwrap())
                .await
                .0,
            StatusCode::NOT_FOUND
        );

        let (status, error) = app
            .json(
                "POST",
                "/api/printed-pieces",
                &json!({"reference":"Missing","file_id":model}),
            )
            .await;

        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{error}");
        assert_eq!(error["code"], "unknown_reference");

        let (status, error) = app
            .json(
                "POST",
                &format!("/api/printed-pieces/{}/versions", piece["id"]),
                &json!({"copy_from":piece["current_version"]["id"]}),
            )
            .await;

        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{error}");
        assert_eq!(error["code"], "unknown_reference");
        assert_eq!(app.get(&format!("{uri}/uses")).await.1.as_array().unwrap().len(), 1);

        sqlx::query("DELETE FROM deletion_guard").execute(&pool).await.unwrap();

        assert_eq!(app.delete(&uri).await.0, StatusCode::NO_CONTENT);
        assert_eq!(app.get(&uri).await.0, StatusCode::NOT_FOUND);
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn file_library_lists_files_and_their_uses(pool: PgPool) {
        let app = TestApp::new(pool);
        let model = app.upload_file("Base.3mf", b"3MF").await;
        let photo = app.upload_file("Photo.png", b"PNG").await;
        let unused = app.upload_file("Notes.txt", b"Notes").await;

        let (status, piece) = app
            .json(
                "POST",
                "/api/printed-pieces",
                &json!({ "reference": "BASE", "file_id": model }),
            )
            .await;

        assert_eq!(status, StatusCode::CREATED, "{piece}");

        let (status, environment) = app
            .json(
                "POST",
                "/api/environments",
                &json!({ "name": "Workshop", "electricity_price": "0", "usage": "0.5", "labour_rate": "20" }),
            )
            .await;

        assert_eq!(status, StatusCode::CREATED, "{environment}");

        let (status, product) = app
            .json(
                "POST",
                "/api/products",
                &json!({ "category": { "name": "Lamp" }, "collection": { "name": "Alpha" } }),
            )
            .await;

        assert_eq!(status, StatusCode::CREATED, "{product}");

        let versions_uri = format!("/api/products/{}/versions", product["id"]);

        let (status, version) = app
            .json(
                "POST",
                &versions_uri,
                &json!({ "price": "120", "labour_time": "1800", "environment_id": environment["id"] }),
            )
            .await;

        assert_eq!(status, StatusCode::CREATED, "{version}");

        let version_uri = format!("{versions_uri}/{}", version["id"]);

        let (status, version) = app
            .json("PATCH", &version_uri, &json!({ "model_file_id": model }))
            .await;

        assert_eq!(status, StatusCode::OK, "{version}");
        assert_eq!(version["model_file_id"], model);

        let (status, attachment) = app
            .json(
                "POST",
                &format!("{version_uri}/files"),
                &json!({ "file_id": model, "file_type": { "name": "Drawing" } }),
            )
            .await;

        assert_eq!(status, StatusCode::CREATED, "{attachment}");

        let (status, variant) = app
            .json(
                "POST",
                &format!("{version_uri}/variants"),
                &json!({ "values": [], "photo_file_id": photo }),
            )
            .await;

        assert_eq!(status, StatusCode::CREATED, "{variant}");

        let (status, files) = app.get("/api/files").await;

        assert_eq!(status, StatusCode::OK, "{files}");
        assert_eq!(files[0]["id"], model);
        assert_eq!(files[0]["name"], "Base.3mf");
        assert_eq!(files[0]["size"], "3");
        assert_eq!(files[0]["uses"], 2, "one piece version and one product version");
        assert_eq!(files[1]["id"], unused);
        assert_eq!(files[1]["uses"], 0);
        assert_eq!(files[2]["id"], photo);
        assert_eq!(files[2]["uses"], 1);

        let (status, uses) = app.get(&format!("/api/files/{model}/uses")).await;

        assert_eq!(status, StatusCode::OK, "{uses}");
        assert_eq!(
            uses,
            json!([
                {
                    "kind": "printed_piece_model",
                    "printed_piece_id": piece["id"],
                    "printed_piece_version_id": piece["current_version"]["id"],
                    "label": "BASE v1",
                },
                {
                    "kind": "product_attachment",
                    "product_id": product["id"],
                    "product_version_id": version["id"],
                    "label": "Lamp Alpha v1",
                },
                {
                    "kind": "product_model",
                    "product_id": product["id"],
                    "product_version_id": version["id"],
                    "label": "Lamp Alpha v1",
                },
            ]),
        );

        let (status, uses) = app.get(&format!("/api/files/{photo}/uses")).await;

        assert_eq!(status, StatusCode::OK, "{uses}");
        assert_eq!(
            uses,
            json!([{
                "kind": "variant_photo",
                "product_id": product["id"],
                "product_version_id": version["id"],
                "product_variant_id": variant["id"],
                "label": variant["sku"],
            }]),
        );
        assert_eq!(
            app.get(&format!("/api/files/{unused}/uses")).await,
            (StatusCode::OK, json!([]))
        );

        let (status, error) = app.get("/api/files/999/uses").await;

        assert_eq!(status, StatusCode::NOT_FOUND, "{error}");
        assert_eq!(error["code"], "not_found");
        assert_eq!(
            app.delete(&format!("/api/files/{model}")).await.0,
            StatusCode::NO_CONTENT
        );
        assert_eq!(app.get(&version_uri).await.1["model_file_id"], json!(null));
        assert_eq!(app.get(&format!("{version_uri}/files")).await.1, json!([]));
        assert_eq!(
            app.get(&format!("/api/printed-pieces/{}", piece["id"])).await.1["current_version"]["file_id"],
            json!(null)
        );
        assert_eq!(
            app.delete(&format!("/api/files/{photo}")).await.0,
            StatusCode::NO_CONTENT
        );
        assert_eq!(
            app.get(&format!("{version_uri}/variants/{}", variant["id"])).await.1["photo_file_id"],
            json!(null)
        );
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn listing_for_a_field_keeps_only_available_compatible_files(pool: PgPool) {
        let app = TestApp::new(pool.clone());
        let piece = app.upload_file("a.3mf", MODEL).await;
        let broken = app.upload_file("b.3mf", MODEL).await;
        let step = app.upload_file("c.step", b"STEP").await;
        let photo = app.upload_file("d.png", b"PNG").await;
        let notice = app.upload_file("e.pdf", b"PDF").await;

        let key: String = sqlx::query_scalar("SELECT storage_key FROM files WHERE id = $1")
            .bind(broken.as_i64().unwrap())
            .fetch_one(&pool)
            .await
            .unwrap();

        fs::remove_file(app.storage_dir().join(key)).unwrap();

        let ids = |body: serde_json::Value| -> Vec<serde_json::Value> {
            body.as_array()
                .unwrap()
                .iter()
                .map(|entry| entry["id"].clone())
                .collect()
        };

        assert_eq!(
            ids(app.get("/api/files?field=printed_model").await.1),
            vec![piece.clone()]
        );
        assert_eq!(
            ids(app.get("/api/files?field=assembled_model").await.1),
            vec![piece.clone(), step.clone()]
        );
        assert_eq!(ids(app.get("/api/files?field=photo").await.1), vec![photo.clone()]);
        assert_eq!(
            ids(app.get("/api/files?field=attachment").await.1),
            vec![piece, step, photo, notice]
        );

        let (status, error) = app.get("/api/files?field=unknown").await;

        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(error["code"], "invalid_input");
    }
}
