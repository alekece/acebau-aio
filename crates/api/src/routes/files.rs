//! Files, such as the 3MF models of printed pieces: received, read and replaced whole. The database holds their
//! metadata and the storage their content.

use acebau_database::{
    Connection, Database, IsolationLevel, Record,
    models::{File, FileId},
    types::FileName,
    views::{FileListing, FileUse, FileUseFilter},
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

use crate::{files::Files, json::Json, multipart::Multipart, path::Path, response::ErrorResponse};

type FileRecord = Record<File>;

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
        (status = UNPROCESSABLE_ENTITY, description = "The body is not a multipart form with a `file` field, or the file's name is empty, `.` or `..`, or holds a slash, a backslash or a control character, or the file is a product version's 3D model and the name sent is not a 3MF, STEP or STL file", body = ErrorResponse),
        (status = PAYLOAD_TOO_LARGE, description = "The file is larger than the configured maximum file size, 256 MiB by default, or the whole form is larger than that size plus 1 MiB", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database or the storage cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn upload_file(
    State(mut files): State<Files>,
    form: Multipart,
) -> Result<(StatusCode, Json<FileRecord>), ErrorResponse> {
    let file = files.receive(form).await?;

    Ok((StatusCode::CREATED, Json(files.create(file).await?)))
}

/// Reads a file's name, size and date added.
#[utoipa::path(
    get,
    path = "/api/files/{file_id}",
    tag = "files",
    params(("file_id" = FileId, Path, description = "The file's identifier")),
    responses(
        (status = OK, description = "The file", body = FileRecord),
        (status = NOT_FOUND, description = "No file has this identifier", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn get_file(
    State(mut files): State<Files>,
    Path(file_id): Path<FileId>,
) -> Result<Json<FileRecord>, ErrorResponse> {
    Ok(Json(files.get(file_id).await?))
}

/// Downloads a file's content, named as the file.
#[utoipa::path(
    get,
    path = "/api/files/{file_id}/content",
    tag = "files",
    params(("file_id" = FileId, Path, description = "The file's identifier")),
    responses(
        (status = OK, description = "The file's content, as an attachment with its name", content_type = "application/octet-stream", body = FileContent),
        (status = NOT_FOUND, description = "No file has this identifier", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database or the storage cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn download_file(
    State(mut files): State<Files>,
    Path(file_id): Path<FileId>,
) -> Result<FileContent, ErrorResponse> {
    let (file, content) = files.read(file_id).await?;

    Ok(FileContent {
        name: file.data.name,
        content,
    })
}

/// Replaces a file's content and name with the file sent; every other file stays as it is.
#[utoipa::path(
    put,
    path = "/api/files/{file_id}/content",
    tag = "files",
    params(("file_id" = FileId, Path, description = "The file's identifier")),
    request_body(content = FileForm, content_type = "multipart/form-data"),
    responses(
        (status = OK, description = "The file as replaced", body = FileRecord),
        (status = NOT_FOUND, description = "No file has this identifier", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "The body is not a multipart form with a `file` field, or the file's name is empty, `.` or `..`, or holds a slash, a backslash or a control character", body = ErrorResponse),
        (status = PAYLOAD_TOO_LARGE, description = "The file is larger than the configured maximum file size, 256 MiB by default, or the whole form is larger than that size plus 1 MiB", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database or the storage cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn replace_file(
    State(mut files): State<Files>,
    Path(file_id): Path<FileId>,
    form: Multipart,
) -> Result<Json<FileRecord>, ErrorResponse> {
    let file = files.receive(form).await?;

    Ok(Json(files.replace(file_id, file).await?))
}

/// Lists the files with the number of records that hold each file, by name.
#[utoipa::path(
    get,
    path = "/api/files",
    tag = "files",
    responses(
        (status = OK, description = "The files and their use counts, by name", body = Vec<FileListing>),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn list_files(State(mut database): State<Database>) -> Result<Json<Vec<FileListing>>, ErrorResponse> {
    Ok(Json(database.view::<FileListing>().fetch_all().await?))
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
            fs::read_dir(app.storage_dir()).unwrap().count(),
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
    async fn an_incomplete_replacement_keeps_the_previous_file(pool: PgPool) {
        let app = TestApp::new(pool);
        let (_, file) = app.upload("POST", "/api/files", "socle.3mf", MODEL).await;
        let boundary = "acebau-test-boundary";
        let body = format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; \
             filename=\"replacement.3mf\"\r\n\r\nreplacement\r\n--{boundary}"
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
                },
                {
                    "kind": "product_attachment",
                    "product_id": product["id"],
                    "product_version_id": version["id"],
                },
                {
                    "kind": "product_model",
                    "product_id": product["id"],
                    "product_version_id": version["id"],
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
            }]),
        );
        assert_eq!(
            app.get(&format!("/api/files/{unused}/uses")).await,
            (StatusCode::OK, json!([]))
        );

        let (status, error) = app.get("/api/files/999/uses").await;

        assert_eq!(status, StatusCode::NOT_FOUND, "{error}");
        assert_eq!(error["code"], "not_found");
    }
}
