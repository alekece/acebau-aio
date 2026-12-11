//! The pieces printed in 3D, with every version of their 3MF model.

use acebau_database::{
    Connection, Database, Page, PageQuery, ReadOnlyRepository, Record, Repository,
    models::{
        File, FileId, NewPrintedPiece, PrintedPiece, PrintedPieceId, PrintedPiecePatch, PrintedPieceRepository,
        PrintedPieceVersion,
    },
};
use axum::{extract::State, http::StatusCode};
use serde::Deserialize;
use utoipa::ToSchema;

use crate::{files::Files, json::Json, path::Path, query::Query, response::ErrorResponse, routes::crud};

type PrintedPieceRecord = Record<PrintedPiece>;
type PrintedPiecePage = Page<Record<PrintedPiece>>;

/// A version to add to a printed piece.
#[derive(Debug, Deserialize, ToSchema)]
pub struct NewPrintedPieceVersion {
    /// Its file, received beforehand, which no other version holds.
    file_id: FileId,
}

/// Lists every printed piece, or a page of them with how many there are, ordered by reference.
#[utoipa::path(
    get,
    path = "/api/printed-pieces",
    tag = "printed pieces",
    params(PageQuery),
    responses(
        (status = OK, description = "The printed pieces or a page of them, ordered by reference, with how many there are", body = PrintedPiecePage),
        (status = UNPROCESSABLE_ENTITY, description = "A query parameter is malformed, or an offset comes without a limit", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn list_printed_pieces(
    database: State<Database>,
    query: Query<PageQuery>,
) -> Result<Json<PrintedPiecePage>, ErrorResponse> {
    crud::list::<PrintedPiece>(database, query).await
}

/// Creates a printed piece, with a file received beforehand as its version 1, which is current, when given; without
/// it, the piece has no version yet.
#[utoipa::path(
    post,
    path = "/api/printed-pieces",
    tag = "printed pieces",
    request_body = NewPrintedPiece,
    responses(
        (status = CREATED, description = "The created printed piece", body = PrintedPieceRecord),
        (status = UNPROCESSABLE_ENTITY, description = "The body is malformed, a value breaks a rule, the file does not exist (`unknown_reference`), or another version holds it (`invalid_input`)", body = ErrorResponse),
        (status = CONFLICT, description = "Another printed piece has this reference", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn create_printed_piece(
    database: State<Database>,
    new: Json<NewPrintedPiece>,
) -> Result<(StatusCode, Json<PrintedPieceRecord>), ErrorResponse> {
    crud::create::<PrintedPiece>(database, new).await
}

/// Reads a printed piece.
#[utoipa::path(
    get,
    path = "/api/printed-pieces/{id}",
    tag = "printed pieces",
    params(("id" = PrintedPieceId, Path, description = "The printed piece's identifier")),
    responses(
        (status = OK, description = "The printed piece", body = PrintedPieceRecord),
        (status = NOT_FOUND, description = "No printed piece has this identifier", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn get_printed_piece(
    database: State<Database>,
    id: Path<PrintedPieceId>,
) -> Result<Json<PrintedPieceRecord>, ErrorResponse> {
    crud::get::<PrintedPiece>(database, id).await
}

/// Changes the fields the body holds and keeps the others; `null` clears the description. A current version given
/// makes that version current. An empty JSON object changes nothing and answers the printed piece as it is.
#[utoipa::path(
    patch,
    path = "/api/printed-pieces/{id}",
    tag = "printed pieces",
    params(("id" = PrintedPieceId, Path, description = "The printed piece's identifier")),
    request_body = PrintedPiecePatch,
    responses(
        (status = OK, description = "The printed piece as saved", body = PrintedPieceRecord),
        (status = NOT_FOUND, description = "No printed piece has this identifier", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "The body is malformed, a value breaks a rule, or the current version is none of the piece's (`unknown_reference`)", body = ErrorResponse),
        (status = CONFLICT, description = "Another printed piece has this reference", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn update_printed_piece(
    database: State<Database>,
    id: Path<PrintedPieceId>,
    patch: Json<PrintedPiecePatch>,
) -> Result<Json<PrintedPieceRecord>, ErrorResponse> {
    crud::update::<PrintedPiece>(database, id, patch).await
}

/// Deletes a printed piece for good, with its versions and their files.
#[utoipa::path(
    delete,
    path = "/api/printed-pieces/{id}",
    tag = "printed pieces",
    params(("id" = PrintedPieceId, Path, description = "The printed piece's identifier")),
    responses(
        (status = NO_CONTENT, description = "The printed piece, its versions and their files are deleted"),
        (status = NOT_FOUND, description = "No printed piece has this identifier", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn delete_printed_piece(
    State(mut database): State<Database>,
    State(files): State<Files>,
    Path(id): Path<PrintedPieceId>,
) -> Result<StatusCode, ErrorResponse> {
    let mut transaction = database.begin().await?;
    let versions = PrintedPieceRepository::versions(&mut transaction, id).await?;
    let file_ids: Vec<FileId> = versions.iter().map(|version| version.file_id).collect();
    let deleted = ReadOnlyRepository::<File>::fetch_many(&mut transaction, &file_ids).await?;

    Repository::<PrintedPiece>::delete(&mut transaction, id).await?;
    transaction.commit().await?;
    files.discard(&deleted).await;

    Ok(StatusCode::NO_CONTENT)
}

/// Lists the versions of a printed piece, from the first; none when it has no version yet.
#[utoipa::path(
    get,
    path = "/api/printed-pieces/{id}/versions",
    tag = "printed pieces",
    params(("id" = PrintedPieceId, Path, description = "The printed piece's identifier")),
    responses(
        (status = OK, description = "The versions, from the first, none when the piece has no version yet", body = Vec<PrintedPieceVersion>),
        (status = NOT_FOUND, description = "No printed piece has this identifier", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn list_printed_piece_versions(
    State(mut database): State<Database>,
    Path(id): Path<PrintedPieceId>,
) -> Result<Json<Vec<PrintedPieceVersion>>, ErrorResponse> {
    Ok(Json(PrintedPieceRepository::versions(&mut database, id).await?))
}

/// Adds a version holding a file received beforehand, numbered after the piece's last one or 1 for its first, and
/// makes it current.
/// Older versions keep their files.
#[utoipa::path(
    post,
    path = "/api/printed-pieces/{id}/versions",
    tag = "printed pieces",
    params(("id" = PrintedPieceId, Path, description = "The printed piece's identifier")),
    request_body = NewPrintedPieceVersion,
    responses(
        (status = CREATED, description = "The added version, now current", body = PrintedPieceVersion),
        (status = NOT_FOUND, description = "No printed piece has this identifier", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "The body is malformed, the file does not exist (`unknown_reference`), or another version holds it (`invalid_input`)", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn add_printed_piece_version(
    State(mut database): State<Database>,
    Path(id): Path<PrintedPieceId>,
    Json(new): Json<NewPrintedPieceVersion>,
) -> Result<(StatusCode, Json<PrintedPieceVersion>), ErrorResponse> {
    let version = PrintedPieceRepository::add_version(&mut database, id, new.file_id).await?;

    Ok((StatusCode::CREATED, Json(version)))
}

#[cfg(test)]
mod tests {
    use std::fs;

    use axum::http::StatusCode;
    use serde_json::{Value, json};
    use sqlx::PgPool;

    use crate::testing::TestApp;

    /// The start of a 3MF file, which is a ZIP archive, with bytes that are not UTF-8.
    const MODEL: &[u8] = b"PK\x03\x04\x14\x00\x00\x00\x08\x00\xff\xfe3D/3dmodel.model";

    /// Uploads a file named `name` holding `content`, checking it is received, and returns its identifier.
    async fn upload(app: &TestApp, name: &str, content: &[u8]) -> Value {
        let (status, file) = app.upload("POST", "/api/files", name, content).await;

        assert_eq!(status, StatusCode::CREATED, "{file}");

        file["id"].clone()
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn a_piece_keeps_every_version_and_deleting_it_deletes_their_files(pool: PgPool) {
        let app = TestApp::new(pool);
        let first = upload(&app, "ONDRA-SOCLE-M.3mf", MODEL).await;

        let (status, piece) = app
            .json(
                "POST",
                "/api/printed-pieces",
                &json!({ "reference": "ONDRA-SOCLE-M", "file_id": first }),
            )
            .await;

        assert_eq!(status, StatusCode::CREATED, "{piece}");
        assert_eq!(piece["current_version"], 1);
        assert_eq!(piece["description"], Value::Null);

        let uri = format!("/api/printed-pieces/{}", piece["id"]);
        let second = upload(&app, "ONDRA-SOCLE-M v2.3mf", b"second").await;

        let (status, version) = app
            .json("POST", &format!("{uri}/versions"), &json!({ "file_id": second }))
            .await;

        assert_eq!(status, StatusCode::CREATED, "{version}");
        assert_eq!(version, json!({ "number": 2, "file_id": second }));

        let (_, piece) = app.get(&uri).await;

        assert_eq!(piece["current_version"], 2, "a new version makes itself current");

        let (status, piece) = app.json("PATCH", &uri, &json!({ "current_version": 1 })).await;

        assert_eq!(status, StatusCode::OK, "{piece}");
        assert_eq!(piece["current_version"], 1);

        let (status, versions) = app.get(&format!("{uri}/versions")).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(
            versions,
            json!([{ "number": 1, "file_id": first }, { "number": 2, "file_id": second }])
        );

        let (status, _, content) = app.download(&format!("/api/files/{first}/content")).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(content, MODEL, "the first version's file is unchanged");

        let (status, _) = app
            .upload(
                "PUT",
                &format!("/api/files/{second}/content"),
                "corrected.3mf",
                b"fixed",
            )
            .await;

        assert_eq!(status, StatusCode::OK, "any version's file can be corrected");

        let (status, _) = app.delete(&uri).await;

        assert_eq!(status, StatusCode::NO_CONTENT);

        for gone in [
            uri.clone(),
            format!("{uri}/versions"),
            format!("/api/files/{first}"),
            format!("/api/files/{second}"),
        ] {
            let (status, _) = app.get(&gone).await;

            assert_eq!(status, StatusCode::NOT_FOUND, "{gone}");
        }

        assert_eq!(
            fs::read_dir(app.storage_dir()).unwrap().count(),
            0,
            "the versions' contents are deleted"
        );
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn a_piece_has_no_current_version_until_its_first_version_is_added(pool: PgPool) {
        let app = TestApp::new(pool);

        let (status, piece) = app
            .json(
                "POST",
                "/api/printed-pieces",
                &json!({ "reference": "ONDRA-SOCLE-L", "description": "Socle, grande taille" }),
            )
            .await;

        assert_eq!(status, StatusCode::CREATED, "{piece}");
        assert_eq!(piece["current_version"], Value::Null);

        let uri = format!("/api/printed-pieces/{}", piece["id"]);
        let (status, versions) = app.get(&format!("{uri}/versions")).await;

        assert_eq!((status, versions), (StatusCode::OK, json!([])));

        let (status, body) = app.json("PATCH", &uri, &json!({ "current_version": 1 })).await;

        assert_eq!(
            (status, body["code"].as_str()),
            (StatusCode::UNPROCESSABLE_ENTITY, Some("unknown_reference")),
            "no version to make current"
        );

        let file = upload(&app, "ONDRA-SOCLE-L.3mf", MODEL).await;

        let (status, version) = app
            .json("POST", &format!("{uri}/versions"), &json!({ "file_id": file }))
            .await;

        assert_eq!(status, StatusCode::CREATED, "{version}");
        assert_eq!(version, json!({ "number": 1, "file_id": file }));

        let (_, piece) = app.get(&uri).await;

        assert_eq!(piece["current_version"], 1, "the first version becomes current");

        let (status, _) = app.delete(&uri).await;

        assert_eq!(status, StatusCode::NO_CONTENT);
        assert_eq!(fs::read_dir(app.storage_dir()).unwrap().count(), 0);
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn a_piece_refuses_a_taken_reference_a_missing_or_shared_file_and_a_version_it_lacks(pool: PgPool) {
        let app = TestApp::new(pool);
        let file = upload(&app, "socle.3mf", MODEL).await;

        let (_, piece) = app
            .json(
                "POST",
                "/api/printed-pieces",
                &json!({ "reference": "ONDRA-SOCLE-M", "description": "Socle", "file_id": file }),
            )
            .await;
        let uri = format!("/api/printed-pieces/{}", piece["id"]);
        let other = upload(&app, "abat-jour.3mf", b"abat-jour").await;

        for (new, status, code) in [
            (
                json!({ "reference": "ONDRA-SOCLE-M", "file_id": other }),
                StatusCode::CONFLICT,
                "name_taken",
            ),
            (
                json!({ "reference": "ONDRA-SOCLE-L", "file_id": 0 }),
                StatusCode::UNPROCESSABLE_ENTITY,
                "unknown_reference",
            ),
            (
                json!({ "reference": "ONDRA-SOCLE-L", "file_id": file }),
                StatusCode::UNPROCESSABLE_ENTITY,
                "invalid_input",
            ),
        ] {
            let (actual, body) = app.json("POST", "/api/printed-pieces", &new).await;

            assert_eq!((actual, body["code"].as_str()), (status, Some(code)), "{new}");
        }

        let (status, body) = app
            .json("POST", &format!("{uri}/versions"), &json!({ "file_id": file }))
            .await;

        assert_eq!(
            (status, body["code"].as_str()),
            (StatusCode::UNPROCESSABLE_ENTITY, Some("invalid_input"))
        );

        let (status, body) = app.json("PATCH", &uri, &json!({ "current_version": 2 })).await;

        assert_eq!(
            (status, body["code"].as_str()),
            (StatusCode::UNPROCESSABLE_ENTITY, Some("unknown_reference"))
        );

        let (_, read) = app.get(&uri).await;

        assert_eq!(read, piece, "nothing refused is saved");

        for missing in ["/api/printed-pieces/0", "/api/printed-pieces/0/versions"] {
            let (status, _) = app.get(missing).await;

            assert_eq!(status, StatusCode::NOT_FOUND, "{missing}");
        }

        let (status, _) = app
            .json("POST", "/api/printed-pieces/0/versions", &json!({ "file_id": other }))
            .await;

        assert_eq!(status, StatusCode::NOT_FOUND);

        let (status, _) = app.delete("/api/printed-pieces/0").await;

        assert_eq!(status, StatusCode::NOT_FOUND);
    }
}
