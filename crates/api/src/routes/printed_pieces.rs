//! The pieces printed in 3D, with every version of their 3MF model.

use acebau_database::{
    Connection, Database, DeletionImpact, Expanded, IsolationLevel, Page, PageQuery, Record,
    models::{
        FileField, NewPrintProfile, NewPrintedPiece, NewPrintedPieceVersion, PrintProfile, PrintProfileFilter,
        PrintProfileId, PrintProfilePatch, PrintedPiece, PrintedPieceId, PrintedPiecePatch, PrintedPieceVersion,
        PrintedPieceVersionFilter, PrintedPieceVersionId, PrintedPieceVersionPatch,
    },
    types::{NonBlank, Positive},
};
use axum::{extract::State, http::StatusCode};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::{
    file::FileLibrary,
    json::Json,
    path::Path,
    query::{Query, Replacement},
    response::ErrorResponse,
};

type PrintedPieceVersionRecord = Record<PrintedPieceVersion>;
type PrintProfileRecord = Record<PrintProfile>;
type PrintedPiecePage = Page<PrintedPieceResponse>;

/// A printed piece with its current version.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct PrintedPieceResponse {
    pub id: PrintedPieceId,
    /// Unique among pieces: the product, the piece and the size, such as `ORBIT-SOCLE-M`.
    pub reference: NonBlank,
    /// The version shown and printed, one of the piece's own.
    pub current_version: PrintedPieceVersionRecord,
    /// The number given to the piece's latest version; a deleted version's number is never given again.
    #[schema(value_type = i32, minimum = 1)]
    pub last_version_number: Positive<i32>,
    /// How many print profiles its current version has.
    pub profile_count: usize,
    /// The best rated print profile of its current version, then the fastest; null without profiles.
    #[schema(required = true)]
    pub best_profile: Option<PrintProfileRecord>,
}

/// A version to add to a printed piece: blank, or starting from parts of one of the piece's versions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, ToSchema)]
#[schema(as = NewPrintedPieceVersion)]
pub struct NewPrintedPieceVersionBody {
    /// The version of the same piece to copy the parts asked for from. Without it, the version starts blank.
    #[serde(default)]
    pub copy_from: Option<PrintedPieceVersionId>,
    /// Whether a copy starts with the description of the version it copies; `true` by default.
    #[serde(default = "acebau_database::serde::boolean_true")]
    pub copy_description: bool,
    /// Whether a copy links the same library file as its source; `true` by default.
    #[serde(default = "acebau_database::serde::boolean_true")]
    pub copy_file: bool,
    /// Whether a copy starts with copies of the print profiles of the version it copies; `true` by default.
    #[serde(default = "acebau_database::serde::boolean_true")]
    pub copy_print_profiles: bool,
}

impl From<Record<Expanded<PrintedPiece>>> for PrintedPieceResponse {
    fn from(piece: Record<Expanded<PrintedPiece>>) -> Self {
        let Expanded { entity, metadata } = piece.data;

        Self {
            id: piece.id,
            reference: entity.reference,
            current_version: Record {
                id: entity.current_version_id,
                data: metadata.current_version,
            },
            last_version_number: entity.last_version_number,
            profile_count: metadata.current_profiles.count,
            best_profile: metadata.current_profiles.best,
        }
    }
}

/// Lists every printed piece with its current version, or a page of them with how many there are, ordered by
/// reference.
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
    State(mut database): State<Database>,
    Query(query): Query<PageQuery>,
) -> Result<Json<PrintedPiecePage>, ErrorResponse> {
    let page = database.repository::<PrintedPiece>().expand().fetch_page(query).await?;

    Ok(Json(page.map(Into::into)))
}

/// Creates a printed piece with its version 1, which is current, with an optional description, file and copies
/// of another version’s print profiles.
#[utoipa::path(
    post,
    path = "/api/printed-pieces",
    tag = "printed pieces",
    request_body = NewPrintedPiece,
    responses(
        (status = CREATED, description = "The created printed piece", body = PrintedPieceResponse),
        (status = UNPROCESSABLE_ENTITY, description = "The body is malformed, a value breaks a rule, or the file or source version does not exist (`unknown_reference`)", body = ErrorResponse),
        (status = CONFLICT, description = "Another printed piece has this reference", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn create_printed_piece(
    State(mut database): State<Database>,
    State(file_library): State<FileLibrary>,
    Json(new): Json<NewPrintedPiece>,
) -> Result<(StatusCode, Json<PrintedPieceResponse>), ErrorResponse> {
    let mut transaction = database.begin().await?;

    file_library
        .check_selection(&mut transaction, new.file_id, FileField::PrintedModel)
        .await?;

    let piece = transaction.repository::<PrintedPiece>().expand().insert(&new).await?;

    transaction.commit().await?;

    Ok((StatusCode::CREATED, Json(piece.into())))
}

/// Reads a printed piece with its current version.
#[utoipa::path(
    get,
    path = "/api/printed-pieces/{printed_piece_id}",
    tag = "printed pieces",
    params(("printed_piece_id" = PrintedPieceId, Path, description = "The printed piece's identifier")),
    responses(
        (status = OK, description = "The printed piece", body = PrintedPieceResponse),
        (status = NOT_FOUND, description = "No printed piece has this identifier", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn get_printed_piece(
    State(mut database): State<Database>,
    Path(printed_piece_id): Path<PrintedPieceId>,
) -> Result<Json<PrintedPieceResponse>, ErrorResponse> {
    let record = database
        .repository::<PrintedPiece>()
        .expand()
        .fetch_by_id(printed_piece_id)
        .await?;

    Ok(Json(record.into()))
}

/// Changes the fields the body holds and keeps the others: the reference, and the current version, one of the
/// piece's own. An empty JSON object changes nothing and answers the printed piece as it is.
#[utoipa::path(
    patch,
    path = "/api/printed-pieces/{printed_piece_id}",
    tag = "printed pieces",
    params(("printed_piece_id" = PrintedPieceId, Path, description = "The printed piece's identifier")),
    request_body = PrintedPiecePatch,
    responses(
        (status = OK, description = "The printed piece as saved", body = PrintedPieceResponse),
        (status = NOT_FOUND, description = "No printed piece has this identifier", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "The body is malformed, a value breaks a rule, or the current version is none of the piece's (`unknown_reference`)", body = ErrorResponse),
        (status = CONFLICT, description = "Another printed piece has this reference", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn update_printed_piece(
    State(mut database): State<Database>,
    Path(printed_piece_id): Path<PrintedPieceId>,
    Json(patch): Json<PrintedPiecePatch>,
) -> Result<Json<PrintedPieceResponse>, ErrorResponse> {
    let record = database
        .repository::<PrintedPiece>()
        .expand()
        .patch(printed_piece_id, patch)
        .await?;

    Ok(Json(record.into()))
}

/// Lists what deleting a printed piece deletes with it: its versions, which are part of it, each taking its print
/// profiles, and the recipe lines using them, which name `printed_piece_version_id`.
#[utoipa::path(
    get,
    path = "/api/printed-pieces/{printed_piece_id}/deletion-impact",
    tag = "printed pieces",
    params(("printed_piece_id" = PrintedPieceId, Path, description = "The printed piece's identifier")),
    responses(
        (status = OK, description = "What deleting the printed piece deletes with it, by kind then label", body = Vec<DeletionImpact>),
        (status = NOT_FOUND, description = "No printed piece has this identifier", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn get_printed_piece_deletion_impact(
    State(mut database): State<Database>,
    Path(printed_piece_id): Path<PrintedPieceId>,
) -> Result<Json<Vec<DeletionImpact>>, ErrorResponse> {
    let impacts = database
        .repository::<PrintedPiece>()
        .deletion_impact(printed_piece_id)
        .await?;

    Ok(Json(impacts))
}

/// Deletes a printed piece for good, with its versions, their print profiles and the recipe lines using them.
#[utoipa::path(
    delete,
    path = "/api/printed-pieces/{printed_piece_id}",
    tag = "printed pieces",
    params(("printed_piece_id" = PrintedPieceId, Path, description = "The printed piece's identifier")),
    responses(
        (status = NO_CONTENT, description = "The printed piece, its versions, and their print profiles are deleted"),
        (status = NOT_FOUND, description = "No printed piece has this identifier", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn delete_printed_piece(
    State(mut database): State<Database>,
    Path(printed_piece_id): Path<PrintedPieceId>,
) -> Result<StatusCode, ErrorResponse> {
    database.repository::<PrintedPiece>().delete(printed_piece_id).await?;

    Ok(StatusCode::NO_CONTENT)
}

/// Lists the versions of a printed piece, from the first.
#[utoipa::path(
    get,
    path = "/api/printed-pieces/{printed_piece_id}/versions",
    tag = "printed pieces",
    params(("printed_piece_id" = PrintedPieceId, Path, description = "The printed piece's identifier")),
    responses(
        (status = OK, description = "The versions, from the first", body = Vec<PrintedPieceVersionRecord>),
        (status = NOT_FOUND, description = "No printed piece has this identifier", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn list_printed_piece_versions(
    State(mut database): State<Database>,
    Path(printed_piece_id): Path<PrintedPieceId>,
) -> Result<Json<Vec<PrintedPieceVersionRecord>>, ErrorResponse> {
    let mut transaction = database.begin_with(IsolationLevel::RepeatableRead).await?;

    transaction
        .repository::<PrintedPiece>()
        .ensure_exists(printed_piece_id)
        .await?;

    let versions = transaction
        .repository::<PrintedPieceVersion>()
        .find(PrintedPieceVersionFilter::from_printed_piece(printed_piece_id))
        .await?;

    transaction.commit().await?;

    Ok(Json(versions))
}

/// Adds a version numbered one more than the last number the piece gave, blank or copied from one of its versions,
/// and makes it current. A copy links the same file and starts with copies of the print profiles unless asked not to.
#[utoipa::path(
    post,
    path = "/api/printed-pieces/{printed_piece_id}/versions",
    tag = "printed pieces",
    params(("printed_piece_id" = PrintedPieceId, Path, description = "The printed piece's identifier")),
    request_body = NewPrintedPieceVersionBody,
    responses(
        (status = CREATED, description = "The added version, now current", body = PrintedPieceVersionRecord),
        (status = NOT_FOUND, description = "No printed piece has this identifier, or the version to copy is none of its own", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "The body is malformed or the model to copy has missing or incompatible content", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn add_printed_piece_version(
    State(mut database): State<Database>,
    State(file_library): State<FileLibrary>,
    Path(printed_piece_id): Path<PrintedPieceId>,
    Json(body): Json<NewPrintedPieceVersionBody>,
) -> Result<(StatusCode, Json<PrintedPieceVersionRecord>), ErrorResponse> {
    let new = NewPrintedPieceVersion {
        copy_from: body.copy_from,
        copy_description: body.copy_description,
        copy_file: body.copy_file,
        copy_print_profiles: body.copy_print_profiles,
    };

    let mut transaction = database.begin().await?;

    let version = transaction
        .repository::<PrintedPieceVersion>()
        .insert(&(printed_piece_id, new))
        .await?;

    file_library
        .check_selection(&mut transaction, version.file_id, FileField::PrintedModel)
        .await?;
    transaction.commit().await?;

    Ok((StatusCode::CREATED, Json(version)))
}

/// Changes the fields the body holds and keeps the others; `null` clears the description or the file.
#[utoipa::path(
    patch,
    path = "/api/printed-pieces/{printed_piece_id}/versions/{printed_piece_version_id}",
    tag = "printed pieces",
    params(
        ("printed_piece_id" = PrintedPieceId, Path, description = "The printed piece's identifier"),
        ("printed_piece_version_id" = PrintedPieceVersionId, Path, description = "The version's identifier"),
    ),
    request_body = PrintedPieceVersionPatch,
    responses(
        (status = OK, description = "The version as saved", body = PrintedPieceVersionRecord),
        (status = NOT_FOUND, description = "The printed piece has no version with this identifier", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "The body is malformed, a value breaks a rule, or the file does not exist (`unknown_reference`)", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn update_printed_piece_version(
    State(mut database): State<Database>,
    State(file_library): State<FileLibrary>,
    Path((printed_piece_id, printed_piece_version_id)): Path<(PrintedPieceId, PrintedPieceVersionId)>,
    Json(patch): Json<PrintedPieceVersionPatch>,
) -> Result<Json<PrintedPieceVersionRecord>, ErrorResponse> {
    let mut transaction = database.begin().await?;

    file_library
        .check_selection(&mut transaction, patch.file_id.flatten(), FileField::PrintedModel)
        .await?;

    let version = transaction
        .repository::<PrintedPieceVersion>()
        .child(printed_piece_id)
        .patch(printed_piece_version_id, patch)
        .await?;

    transaction.commit().await?;

    Ok(Json(version))
}

/// Lists what deleting a version of a printed piece deletes with it: its print profiles, which are part of it, the
/// recipe lines using it, which name `printed_piece_version_id`, which a replacement given to the deletion takes
/// instead, and its piece when it is the piece's last version.
#[utoipa::path(
    get,
    path = "/api/printed-pieces/{printed_piece_id}/versions/{printed_piece_version_id}/deletion-impact",
    tag = "printed pieces",
    params(
        ("printed_piece_id" = PrintedPieceId, Path, description = "The printed piece's identifier"),
        ("printed_piece_version_id" = PrintedPieceVersionId, Path, description = "The version's identifier"),
    ),
    responses(
        (status = OK, description = "What deleting the version deletes with it, by kind then label", body = Vec<DeletionImpact>),
        (status = NOT_FOUND, description = "The printed piece has no version with this identifier", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn get_printed_piece_version_deletion_impact(
    State(mut database): State<Database>,
    Path((printed_piece_id, printed_piece_version_id)): Path<(PrintedPieceId, PrintedPieceVersionId)>,
) -> Result<Json<Vec<DeletionImpact>>, ErrorResponse> {
    let impacts = database
        .repository::<PrintedPieceVersion>()
        .child(printed_piece_id)
        .deletion_impact(printed_piece_version_id)
        .await?;

    Ok(Json(impacts))
}

/// Deletes a version for good, with its print profiles, the recipe lines using it unless a replacement takes them.
/// Deleting the current version names another version of the piece, which becomes current; deleting the last version
/// deletes the piece.
#[utoipa::path(
    delete,
    path = "/api/printed-pieces/{printed_piece_id}/versions/{printed_piece_version_id}",
    tag = "printed pieces",
    params(
        ("printed_piece_id" = PrintedPieceId, Path, description = "The printed piece's identifier"),
        ("printed_piece_version_id" = PrintedPieceVersionId, Path, description = "The version's identifier"),
        ("replacement_id" = Option<PrintedPieceVersionId>, Query, description = "Another version of the piece, which the recipe lines using the deleted one take instead, keeping their filament and count, and which becomes current when the deleted one is; required to delete the current version while others remain"),
    ),
    responses(
        (status = NO_CONTENT, description = "The version and its print profiles are deleted, the recipe lines using it moved to the replacement or deleted, the replacement made current when the version was, and the piece deleted too when it was its last version"),
        (status = NOT_FOUND, description = "The printed piece has no version with this identifier", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "The query is malformed, the replacement is not another version of the piece (`unknown_reference`), or the version is current and other versions remain but no replacement is given (`replacement_required`); nothing changes", body = ErrorResponse),
        (status = CONFLICT, description = "The variants of the listed recipe lines have a line of the replacement in the same filament (`replacement_duplicates`); nothing changes", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn delete_printed_piece_version(
    State(mut database): State<Database>,
    Path((printed_piece_id, printed_piece_version_id)): Path<(PrintedPieceId, PrintedPieceVersionId)>,
    Query(query): Query<Replacement<PrintedPieceVersionId>>,
) -> Result<StatusCode, ErrorResponse> {
    let versions = database.repository::<PrintedPieceVersion>().child(printed_piece_id);

    match query.replacement_id {
        Some(replacement_id) => versions.replace(printed_piece_version_id, replacement_id).await?,
        None => versions.delete(printed_piece_version_id).await?,
    }

    Ok(StatusCode::NO_CONTENT)
}

/// Lists the print profiles of a version of a printed piece, by machine model and nozzle diameter.
#[utoipa::path(
    get,
    path = "/api/printed-pieces/{printed_piece_id}/versions/{printed_piece_version_id}/profiles",
    tag = "printed pieces",
    params(
        ("printed_piece_id" = PrintedPieceId, Path, description = "The printed piece's identifier"),
        ("printed_piece_version_id" = PrintedPieceVersionId, Path, description = "The version's identifier"),
    ),
    responses(
        (status = OK, description = "The version's print profiles, by machine model and nozzle diameter", body = Vec<PrintProfileRecord>),
        (status = NOT_FOUND, description = "The printed piece has no version with this identifier", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn list_print_profiles(
    State(mut database): State<Database>,
    Path((printed_piece_id, printed_piece_version_id)): Path<(PrintedPieceId, PrintedPieceVersionId)>,
) -> Result<Json<Vec<PrintProfileRecord>>, ErrorResponse> {
    let mut transaction = database.begin_with(IsolationLevel::RepeatableRead).await?;

    transaction
        .repository::<PrintedPieceVersion>()
        .child(printed_piece_id)
        .fetch_by_id(printed_piece_version_id)
        .await?;

    let profiles = transaction
        .repository::<PrintProfile>()
        .find(PrintProfileFilter::from_printed_piece_version(printed_piece_version_id))
        .await?;

    transaction.commit().await?;

    Ok(Json(profiles))
}

/// Adds a print profile to a version of a printed piece, for a machine model and nozzle diameter it has no profile for.
#[utoipa::path(
    post,
    path = "/api/printed-pieces/{printed_piece_id}/versions/{printed_piece_version_id}/profiles",
    tag = "printed pieces",
    params(
        ("printed_piece_id" = PrintedPieceId, Path, description = "The printed piece's identifier"),
        ("printed_piece_version_id" = PrintedPieceVersionId, Path, description = "The version's identifier"),
    ),
    request_body = NewPrintProfile,
    responses(
        (status = CREATED, description = "The added print profile", body = PrintProfileRecord),
        (status = NOT_FOUND, description = "The printed piece has no version with this identifier", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "The body is malformed, a value breaks a rule, such as a rating outside 1 to 5, or the machine model does not exist (`unknown_reference`)", body = ErrorResponse),
        (status = CONFLICT, description = "The version has a profile for this machine model and nozzle diameter (`profile_taken`)", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn add_print_profile(
    State(mut database): State<Database>,
    Path((printed_piece_id, printed_piece_version_id)): Path<(PrintedPieceId, PrintedPieceVersionId)>,
    Json(new): Json<NewPrintProfile>,
) -> Result<(StatusCode, Json<PrintProfileRecord>), ErrorResponse> {
    let mut transaction = database.begin().await?;

    transaction
        .repository::<PrintedPieceVersion>()
        .child(printed_piece_id)
        .lock(printed_piece_version_id)
        .await?;

    let profile = transaction
        .repository::<PrintProfile>()
        .insert(&(printed_piece_version_id, new))
        .await?;

    transaction.commit().await?;

    Ok((StatusCode::CREATED, Json(profile)))
}

/// Changes the fields the body holds and keeps the others. An empty JSON object changes nothing and answers the profile
/// as it is.
#[utoipa::path(
    patch,
    path = "/api/printed-pieces/{printed_piece_id}/versions/{printed_piece_version_id}/profiles/{print_profile_id}",
    tag = "printed pieces",
    params(
        ("printed_piece_id" = PrintedPieceId, Path, description = "The printed piece's identifier"),
        ("printed_piece_version_id" = PrintedPieceVersionId, Path, description = "The version's identifier"),
        ("print_profile_id" = PrintProfileId, Path, description = "The print profile's identifier"),
    ),
    request_body = PrintProfilePatch,
    responses(
        (status = OK, description = "The print profile as saved", body = PrintProfileRecord),
        (status = NOT_FOUND, description = "The piece's version has no profile with this identifier", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "The body is malformed, a value breaks a rule, or the machine model does not exist (`unknown_reference`)", body = ErrorResponse),
        (status = CONFLICT, description = "The version has another profile for this machine model and nozzle diameter (`profile_taken`)", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn update_print_profile(
    State(mut database): State<Database>,
    Path((printed_piece_id, printed_piece_version_id, print_profile_id)): Path<(
        PrintedPieceId,
        PrintedPieceVersionId,
        PrintProfileId,
    )>,
    Json(patch): Json<PrintProfilePatch>,
) -> Result<Json<PrintProfileRecord>, ErrorResponse> {
    let mut transaction = database.begin().await?;

    transaction
        .repository::<PrintedPieceVersion>()
        .child(printed_piece_id)
        .lock(printed_piece_version_id)
        .await?;

    let profile = transaction
        .repository::<PrintProfile>()
        .child(printed_piece_version_id)
        .patch(print_profile_id, patch)
        .await?;

    transaction.commit().await?;

    Ok(Json(profile))
}

/// Deletes a print profile of a version for good.
#[utoipa::path(
    delete,
    path = "/api/printed-pieces/{printed_piece_id}/versions/{printed_piece_version_id}/profiles/{print_profile_id}",
    tag = "printed pieces",
    params(
        ("printed_piece_id" = PrintedPieceId, Path, description = "The printed piece's identifier"),
        ("printed_piece_version_id" = PrintedPieceVersionId, Path, description = "The version's identifier"),
        ("print_profile_id" = PrintProfileId, Path, description = "The print profile's identifier"),
    ),
    responses(
        (status = NO_CONTENT, description = "The print profile is deleted"),
        (status = NOT_FOUND, description = "The piece's version has no profile with this identifier", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn delete_print_profile(
    State(mut database): State<Database>,
    Path((printed_piece_id, printed_piece_version_id, print_profile_id)): Path<(
        PrintedPieceId,
        PrintedPieceVersionId,
        PrintProfileId,
    )>,
) -> Result<StatusCode, ErrorResponse> {
    let mut transaction = database.begin().await?;

    transaction
        .repository::<PrintedPieceVersion>()
        .child(printed_piece_id)
        .lock(printed_piece_version_id)
        .await?;
    transaction
        .repository::<PrintProfile>()
        .child(printed_piece_version_id)
        .delete(print_profile_id)
        .await?;
    transaction.commit().await?;

    Ok(StatusCode::NO_CONTENT)
}

#[cfg(test)]
mod tests {
    use std::{fs, time::Duration};

    use acebau_database::{
        IsolationLevel,
        models::{File, FileId},
    };
    use axum::{
        body::Body,
        http::{Request, StatusCode},
    };
    use serde_json::{Value, json};
    use sqlx::PgPool;

    use super::*;
    use crate::testing::TestApp;

    /// The start of a 3MF file, which is a ZIP archive, with bytes that are not UTF-8.
    const MODEL: &[u8] = b"PK\x03\x04\x14\x00\x00\x00\x08\x00\xff\xfe3D/3dmodel.model";

    /// Creates the piece `new`, checking it is created, and returns it.
    async fn create(app: &TestApp, new: &Value) -> Value {
        app.create("/api/printed-pieces", new).await
    }

    /// Adds to the piece at `uri` the version `new`, checking it is added, and returns it.
    async fn add_version(app: &TestApp, uri: &str, new: &Value) -> Value {
        let (status, version) = app.json("POST", &format!("{uri}/versions"), new).await;

        assert_eq!(status, StatusCode::CREATED, "{version}");

        version
    }

    /// The number of contents the storage keeps.
    fn stored_contents(app: &TestApp) -> usize {
        fs::read_dir(app.storage_dir()).unwrap().count()
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn a_new_piece_can_copy_profiles_from_a_specific_version_independently_of_the_file(pool: PgPool) {
        let app = TestApp::new(pool);
        let model = create_machine_model(&app, "P200").await;
        let file = app.upload_file("base.3mf", MODEL).await;
        let source = create(&app, &json!({"reference": "BASE", "file_id": file})).await;
        let uri = format!("/api/printed-pieces/{}", source["id"]);
        let first = &source["current_version"]["id"];
        let profiles = format!("{uri}/versions/{first}/profiles");
        let profile = json!({
            "machine_model_id": model, "nozzle_diameter": "400", "printing_time": "5040",
            "filament_mass": "70", "pieces_per_plate": 3, "quality": 5,
        });
        let original = app.create(&profiles, &profile).await;

        add_version(&app, &uri, &json!({})).await;

        for (reference, file_id) in [("LINKED", file.clone()), ("UNLINKED", Value::Null)] {
            let copy = create(
                &app,
                &json!({
                    "reference": reference, "file_id": file_id, "copy_print_profiles_from": first,
                }),
            )
            .await;
            let version = &copy["current_version"];
            let copied = &copy["best_profile"];

            assert_eq!(version["file_id"], file_id);
            assert_eq!(copy["profile_count"], 1);
            assert_eq!(copied["printed_piece_version_id"], version["id"]);
            assert_ne!(copied["id"], original["id"]);
            assert_eq!(copied["quality"], 5);

            let profile_uri = format!(
                "/api/printed-pieces/{}/versions/{}/profiles/{}",
                copy["id"], version["id"], copied["id"]
            );
            let (status, edited) = app.json("PATCH", &profile_uri, &json!({"quality": 2})).await;

            assert_eq!(status, StatusCode::OK);
            assert_eq!(edited["quality"], 2);
            assert_eq!(app.get(&profiles).await.1, json!([original]));
        }

        let linked = create(&app, &json!({"reference": "FILE", "file_id": file})).await;

        assert_eq!(linked["profile_count"], 0);
        assert_eq!(linked["current_version"]["file_id"], file);
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn a_missing_profile_source_leaves_no_piece(pool: PgPool) {
        let app = TestApp::new(pool);
        let new = json!({"reference": "BASE", "copy_print_profiles_from": 999});
        let (status, error) = app.json("POST", "/api/printed-pieces", &new).await;

        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(error["code"], "unknown_reference");

        create(&app, &json!({"reference": "BASE"})).await;
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn copying_a_version_does_not_wait_for_another_reference_to_its_file(pool: PgPool) {
        let app = TestApp::new(pool.clone());
        let file = app.upload_file("shared.3mf", MODEL).await;
        let piece = create(&app, &json!({"reference":"A", "file_id":file})).await;
        let mut other = pool.begin().await.unwrap();

        sqlx::query("SELECT id FROM files WHERE id = $1 FOR KEY SHARE")
            .bind(file.as_i64().unwrap())
            .execute(&mut *other)
            .await
            .unwrap();

        let uri = format!("/api/printed-pieces/{}/versions", piece["id"]);
        let body = json!({"copy_from":piece["current_version"]["id"]});

        let (status, copy) = tokio::time::timeout(Duration::from_secs(2), app.json("POST", &uri, &body))
            .await
            .expect("another reference must not block a copy");

        assert_eq!(status, StatusCode::CREATED, "{copy}");
        assert_eq!(copy["file_id"], file);
        other.rollback().await.unwrap();
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn a_piece_attached_after_the_delete_snapshot_keeps_its_model(pool: PgPool) {
        let app = TestApp::new(pool.clone());
        let file = app.upload_file("socle.3mf", MODEL).await;
        let piece = create(&app, &json!({ "reference": "SOCLE", "file_id": file })).await;
        let file_id = FileId(file.as_i64().unwrap());
        let piece_id = PrintedPieceId(piece["id"].as_i64().unwrap());
        let mut database = Database::from(pool);

        let mut transaction = database.begin_with(IsolationLevel::RepeatableRead).await.unwrap();

        transaction.repository::<File>().fetch_by_id(file_id).await.unwrap();

        let other = create(&app, &json!({ "reference": "OTHER", "file_id": file })).await;

        transaction.repository::<PrintedPiece>().delete(piece_id).await.unwrap();

        transaction.commit().await.unwrap();

        let (status, _, content) = app
            .send(
                Request::get(format!("/api/files/{file}/content"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await;

        assert_eq!((status, content.as_slice()), (StatusCode::OK, MODEL));

        assert_eq!(other["current_version"]["file_id"], file);
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn a_piece_keeps_every_version_and_a_copy_shares_its_file_until_replaced(pool: PgPool) {
        let app = TestApp::new(pool);
        let file = app.upload_file("ORBIT-SOCLE-M.3mf", MODEL).await;

        let piece = create(
            &app,
            &json!({ "reference": "ORBIT-SOCLE-M", "description": "Socle", "file_id": file }),
        )
        .await;

        let first = piece["current_version"].clone();

        assert_eq!(piece["reference"], "ORBIT-SOCLE-M");
        assert_eq!(
            (
                &first["printed_piece_id"],
                &first["number"],
                &first["description"],
                &first["file_id"]
            ),
            (&piece["id"], &json!(1), &json!("Socle"), &file)
        );

        let uri = format!("/api/printed-pieces/{}", piece["id"]);
        let blank = add_version(&app, &uri, &json!({})).await;

        assert_eq!(
            (
                &blank["printed_piece_id"],
                &blank["number"],
                &blank["description"],
                &blank["file_id"]
            ),
            (&piece["id"], &json!(2), &Value::Null, &Value::Null),
            "a new version starts blank"
        );

        let copy = add_version(&app, &uri, &json!({ "copy_from": first["id"] })).await;
        let copied_file = copy["file_id"].clone();

        assert_eq!((&copy["number"], &copy["description"]), (&json!(3), &json!("Socle")));
        assert_eq!(copied_file, file, "the copy links the same library file");

        let (_, piece) = app.get(&uri).await;

        assert_eq!(piece["current_version"], copy, "a new version makes itself current");

        let (status, _, content) = app
            .send(
                Request::get(format!("/api/files/{copied_file}/content"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await;

        assert_eq!(
            (status, content.as_slice()),
            (StatusCode::OK, MODEL),
            "the copy shares the content"
        );
        assert_eq!(stored_contents(&app), 1, "nothing is stored twice");

        let corrected = app.upload_file("corrected.3mf", b"fixed").await;

        let (status, copy) = app
            .json(
                "PATCH",
                &format!("{uri}/versions/{}", copy["id"]),
                &json!({"file_id": corrected}),
            )
            .await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(copy["file_id"], corrected);

        let (_, _, content) = app
            .send(
                Request::get(format!("/api/files/{file}/content"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await;

        assert_eq!(content, MODEL, "replacing the copy leaves version 1 unchanged");

        let (status, piece) = app
            .json("PATCH", &uri, &json!({ "current_version_id": first["id"] }))
            .await;

        assert_eq!(status, StatusCode::OK, "{piece}");
        assert_eq!(piece["current_version"], first);

        let (status, version) = app
            .json(
                "PATCH",
                &format!("{uri}/versions/{}", blank["id"]),
                &json!({ "description": "À imprimer à l'envers", "file_id": file }),
            )
            .await;

        assert_eq!(status, StatusCode::OK, "{version}");
        assert_eq!(version["file_id"], file, "two versions may hold the same file");

        let (status, versions) = app.get(&format!("{uri}/versions")).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(versions, json!([first, version, copy]), "the versions, from the first");

        let (status, _) = app.delete(&uri).await;

        assert_eq!(status, StatusCode::NO_CONTENT);

        for gone in [uri.clone(), format!("{uri}/versions")] {
            let (status, _) = app.get(&gone).await;

            assert_eq!(status, StatusCode::NOT_FOUND, "{gone}");
        }

        for kept in [file, corrected] {
            assert_eq!(app.get(&format!("/api/files/{kept}")).await.0, StatusCode::OK);
        }

        assert_eq!(stored_contents(&app), 2);
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn deleting_the_current_version_makes_its_replacement_current_and_never_gives_numbers_again(pool: PgPool) {
        let app = TestApp::new(pool);
        let file = app.upload_file("VELIA-FOOT-L.3mf", MODEL).await;
        let piece = create(&app, &json!({ "reference": "VELIA-FOOT-L", "file_id": file })).await;
        let other = create(&app, &json!({ "reference": "VELIA-FOOT-M" })).await;
        let uri = format!("/api/printed-pieces/{}", piece["id"]);
        let first = piece["current_version"].clone();
        let second = add_version(&app, &uri, &json!({ "copy_from": first["id"] })).await;
        let third = add_version(&app, &uri, &json!({})).await;
        let third_uri = format!("{uri}/versions/{}", third["id"]);

        for (refused, code) in [
            (third_uri.clone(), "replacement_required"),
            (
                format!("{third_uri}?replacement_id={}", third["id"]),
                "unknown_reference",
            ),
            (
                format!("{third_uri}?replacement_id={}", other["current_version"]["id"]),
                "unknown_reference",
            ),
        ] {
            let (status, error) = app.delete(&refused).await;

            assert_eq!(
                (status, &error["code"]),
                (StatusCode::UNPROCESSABLE_ENTITY, &json!(code)),
                "{refused}"
            );
        }

        assert_eq!(
            app.get(&uri).await.1["current_version"],
            third,
            "a refused deletion changes nothing"
        );

        let (status, _) = app.delete(&format!("{third_uri}?replacement_id={}", first["id"])).await;

        assert_eq!(status, StatusCode::NO_CONTENT);

        let (_, read) = app.get(&uri).await;

        assert_eq!(read["current_version"], first, "the replacement becomes current");
        assert_eq!(read["last_version_number"], 3, "the piece keeps the last number given");

        let again = add_version(&app, &uri, &json!({})).await;

        assert_eq!(again["number"], 4, "a deleted number is never given again");
        assert_eq!(app.get(&uri).await.1["last_version_number"], 4);

        let (status, _) = app.delete(&format!("{uri}/versions/{}", first["id"])).await;

        assert_eq!(status, StatusCode::NO_CONTENT, "another version needs no replacement");
        assert_eq!(stored_contents(&app), 1, "the copy still keeps the content");

        let (status, _, content) = app
            .send(
                Request::get(format!("/api/files/{}/content", second["file_id"]))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await;

        assert_eq!((status, content.as_slice()), (StatusCode::OK, MODEL));

        for version in [&second, &again] {
            let (status, _) = app.delete(&format!("{uri}/versions/{}", version["id"])).await;

            assert_eq!(status, StatusCode::NO_CONTENT);
        }

        let (status, _) = app.get(&uri).await;

        assert_eq!(
            status,
            StatusCode::NOT_FOUND,
            "deleting the last version deletes the piece"
        );
        assert_eq!(stored_contents(&app), 1);
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn deleting_a_piece_or_a_version_lists_what_it_takes_and_a_replacement_takes_the_recipe_lines(pool: PgPool) {
        let app = TestApp::new(pool);
        let p200 = create_machine_model(&app, "P200").await;
        let piece = create(&app, &json!({ "reference": "DESK-FOOT" })).await;
        let uri = format!("/api/printed-pieces/{}", piece["id"]);
        let v1 = piece["current_version"].clone();
        let v1_uri = format!("{uri}/versions/{}", v1["id"]);

        let profile = json!({
            "machine_model_id": p200, "nozzle_diameter": "400", "printing_time": "3600", "filament_mass": "50", "quality": 4,
        });

        let profile = app.create(&format!("{v1_uri}/profiles"), &profile).await;
        let filament = json!({ "brand": "Filaqo", "kind": { "name": "PLA" }, "colour": "Moka", "shade": "#6f4e37" });
        let filament = app.create("/api/filaments", &filament).await;
        let (variant_uri, [product, version, variant]) = app.create_variant("Desk").await;
        let lines_uri = format!("{variant_uri}/recipe-lines");

        let piece_line = |version: &Value| {
            json!({
                "kind": "printed_piece",
                "printed_piece_id": piece["id"],
                "printed_piece_version_id": version["id"],
                "filament_id": filament["id"],
                "count": 2,
            })
        };

        let line = app.create(&lines_uri, &piece_line(&v1)).await;
        let sku = variant["sku"].as_str().unwrap();
        let piece_item = json!({ "kind": "printed_piece", "id": piece["id"], "label": "DESK-FOOT", "parents": [] });

        let profile_item = json!({
            "kind": "print_profile",
            "id": profile["id"],
            "label": "DESK-FOOT v1 · Bolt Lab P200 · 0.4 mm",
            "parents": [
                { "kind": "printed_piece", "id": piece["id"] },
                { "kind": "printed_piece_version", "id": v1["id"] },
            ],
        });

        let line_item = json!({
            "kind": "recipe_line",
            "id": line["id"],
            "label": format!("Lamp Orbit Desk v1 · {sku} · DESK-FOOT"),
            "parents": [
                { "kind": "product", "id": product["id"] },
                { "kind": "product_version", "id": version["id"] },
                { "kind": "product_variant", "id": variant["id"] },
            ],
        });

        let v1_item = json!({
            "kind": "printed_piece_version",
            "id": v1["id"],
            "label": "DESK-FOOT v1",
            "parents": [{ "kind": "printed_piece", "id": piece["id"] }],
        });

        let deleted = |item: &Value, field: Option<&str>, takes: Value| {
            let mut impact = item.clone();

            impact["effect"] = json!("deleted");
            impact["takes"] = takes;

            if let Some(field) = field {
                impact["field"] = json!(field);
            }

            impact
        };

        let line_impact = deleted(&line_item, Some("printed_piece_version_id"), json!([]));

        assert_eq!(
            app.get(&format!("{v1_uri}/deletion-impact")).await,
            (
                StatusCode::OK,
                json!([
                    deleted(&profile_item, None, json!([])),
                    deleted(&piece_item, None, json!([])),
                    line_impact,
                ])
            ),
            "deleting the last version deletes the piece"
        );

        let v2 = add_version(
            &app,
            &uri,
            &json!({ "copy_from": v1["id"], "copy_print_profiles": false }),
        )
        .await;

        let v2_uri = format!("{uri}/versions/{}", v2["id"]);

        let v2_item = json!({
            "kind": "printed_piece_version",
            "id": v2["id"],
            "label": "DESK-FOOT v2",
            "parents": [{ "kind": "printed_piece", "id": piece["id"] }],
        });

        assert_eq!(
            app.get(&format!("{v1_uri}/deletion-impact")).await,
            (
                StatusCode::OK,
                json!([deleted(&profile_item, None, json!([])), line_impact])
            )
        );
        assert_eq!(
            app.get(&format!("{v2_uri}/deletion-impact")).await,
            (StatusCode::OK, json!([]))
        );
        assert_eq!(
            app.get(&format!("{uri}/deletion-impact")).await,
            (
                StatusCode::OK,
                json!([
                    deleted(&v1_item, None, json!([profile_item])),
                    deleted(&v2_item, None, json!([])),
                    line_impact,
                ])
            )
        );

        for missing in [
            format!(
                "/api/printed-pieces/{}/versions/{}/deletion-impact",
                create(&app, &json!({ "reference": "DESK-ARM" })).await["id"],
                v1["id"]
            ),
            format!("{uri}/versions/0/deletion-impact"),
            "/api/printed-pieces/0/deletion-impact".to_owned(),
        ] {
            assert_eq!(app.get(&missing).await.0, StatusCode::NOT_FOUND, "{missing}");
        }

        let duplicate = app.create(&lines_uri, &piece_line(&v2)).await;
        let (status, error) = app.delete(&format!("{v1_uri}?replacement_id={}", v2["id"])).await;

        assert_eq!(
            (status, &error["code"], &error["items"]),
            (
                StatusCode::CONFLICT,
                &json!("replacement_duplicates"),
                &json!([line_item])
            ),
            "a replacement refuses a line its variant has for the replacement in the same filament"
        );
        assert_eq!(
            app.get(&format!("{v1_uri}/deletion-impact")).await.0,
            StatusCode::OK,
            "a refused replacement changes nothing"
        );
        assert_eq!(
            app.delete(&format!("{lines_uri}/{}", duplicate["id"])).await.0,
            StatusCode::NO_CONTENT
        );
        assert_eq!(
            app.delete(&format!("{v1_uri}?replacement_id={}", v2["id"])).await.0,
            StatusCode::NO_CONTENT
        );

        let (status, lines) = app.get(&lines_uri).await;

        assert_eq!(status, StatusCode::OK, "{lines}");
        assert_eq!(
            (
                lines.as_array().map(Vec::len),
                &lines[0]["id"],
                &lines[0]["printed_piece_version_id"],
                &lines[0]["count"]
            ),
            (Some(1), &line["id"], &v2["id"], &json!(2)),
            "the line takes the replacement and keeps its count"
        );
        assert_eq!(app.get(&format!("{v1_uri}/profiles")).await.0, StatusCode::NOT_FOUND);
        assert_eq!(
            app.get(&uri).await.1["current_version"],
            v2,
            "the replacement stays current"
        );
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn versions_added_at_once_take_their_own_numbers(pool: PgPool) {
        let app = TestApp::new(pool);
        let piece = create(&app, &json!({ "reference": "VELIA-ARM" })).await;
        let uri = format!("/api/printed-pieces/{}", piece["id"]);
        let blank = json!({});
        let (first, second) = tokio::join!(add_version(&app, &uri, &blank), add_version(&app, &uri, &blank));
        let mut numbers = [first["number"].as_i64(), second["number"].as_i64()];

        numbers.sort();

        assert_eq!(numbers, [Some(2), Some(3)]);
        assert_eq!(app.get(&uri).await.1["last_version_number"], 3);
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn a_piece_refuses_a_taken_reference_a_missing_file_and_another_piece_s_version(pool: PgPool) {
        let app = TestApp::new(pool);
        let piece = create(&app, &json!({ "reference": "ORBIT-SOCLE-M", "description": "Socle" })).await;
        let other = create(&app, &json!({ "reference": "ORBIT-ABAT-JOUR" })).await;
        let uri = format!("/api/printed-pieces/{}", piece["id"]);
        let other_version = &other["current_version"]["id"];

        for (new, status, code) in [
            (
                json!({ "reference": "ORBIT-SOCLE-M" }),
                StatusCode::CONFLICT,
                "name_taken",
            ),
            (
                json!({ "reference": "ORBIT-SOCLE-L", "file_id": 0 }),
                StatusCode::UNPROCESSABLE_ENTITY,
                "unknown_reference",
            ),
        ] {
            let (actual, body) = app.json("POST", "/api/printed-pieces", &new).await;

            assert_eq!((actual, body["code"].as_str()), (status, Some(code)), "{new}");
        }

        for (patch, status, code) in [
            (
                json!({ "reference": "ORBIT-ABAT-JOUR" }),
                StatusCode::CONFLICT,
                "name_taken",
            ),
            (
                json!({ "current_version_id": other_version }),
                StatusCode::UNPROCESSABLE_ENTITY,
                "unknown_reference",
            ),
        ] {
            let (actual, body) = app.json("PATCH", &uri, &patch).await;

            assert_eq!((actual, body["code"].as_str()), (status, Some(code)), "{patch}");
        }

        let (status, body) = app
            .json(
                "POST",
                &format!("{uri}/versions"),
                &json!({ "copy_from": other_version }),
            )
            .await;

        assert_eq!(status, StatusCode::NOT_FOUND, "{body}");

        let (status, body) = app
            .json(
                "PATCH",
                &format!("{uri}/versions/{}", piece["current_version"]["id"]),
                &json!({ "file_id": 0 }),
            )
            .await;

        assert_eq!(
            (status, body["code"].as_str()),
            (StatusCode::UNPROCESSABLE_ENTITY, Some("unknown_reference"))
        );

        for (method, version_uri) in [
            ("PATCH", format!("{uri}/versions/{other_version}")),
            ("DELETE", format!("{uri}/versions/{other_version}")),
            ("PATCH", "/api/printed-pieces/0/versions/0".to_owned()),
        ] {
            let (status, _) = app
                .json(method, &version_uri, &json!({ "description": "changed" }))
                .await;

            assert_eq!(status, StatusCode::NOT_FOUND, "{method} {version_uri}");
        }

        let (_, read) = app.get(&uri).await;

        assert_eq!(read, piece, "nothing refused is saved");
        assert_eq!(app.get(&format!("/api/printed-pieces/{}", other["id"])).await.1, other);

        for missing in ["/api/printed-pieces/0", "/api/printed-pieces/0/versions"] {
            let (status, _) = app.get(missing).await;

            assert_eq!(status, StatusCode::NOT_FOUND, "{missing}");
        }

        let (status, _) = app.json("POST", "/api/printed-pieces/0/versions", &json!({})).await;

        assert_eq!(status, StatusCode::NOT_FOUND);

        let (status, _) = app.delete("/api/printed-pieces/0").await;

        assert_eq!(status, StatusCode::NOT_FOUND);
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn a_file_a_version_gives_up_stays_available(pool: PgPool) {
        let app = TestApp::new(pool);
        let file = app.upload_file("socle.3mf", MODEL).await;
        let piece = create(&app, &json!({ "reference": "ORBIT-SOCLE-S", "file_id": file })).await;
        let uri = format!("/api/printed-pieces/{}", piece["id"]);
        let first = &piece["current_version"];
        let second = add_version(&app, &uri, &json!({})).await;

        let (status, _) = app
            .json(
                "PATCH",
                &format!("{uri}/versions/{}", second["id"]),
                &json!({ "file_id": file }),
            )
            .await;

        assert_eq!(status, StatusCode::OK);

        let (status, _) = app
            .json(
                "PATCH",
                &format!("{uri}/versions/{}", first["id"]),
                &json!({ "file_id": null }),
            )
            .await;

        assert_eq!(status, StatusCode::OK);

        let (status, _) = app.get(&format!("/api/files/{file}")).await;

        assert_eq!(status, StatusCode::OK, "the other version still holds the file");

        let replacement = app.upload_file("socle v2.3mf", b"v2").await;

        let (status, _) = app
            .json(
                "PATCH",
                &format!("{uri}/versions/{}", second["id"]),
                &json!({ "file_id": replacement }),
            )
            .await;

        assert_eq!(status, StatusCode::OK);

        let (status, _) = app.get(&format!("/api/files/{file}")).await;

        assert_eq!(status, StatusCode::OK, "a file no version holds stays available");
        assert_eq!(stored_contents(&app), 2, "with its content");
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn a_failed_commit_keeps_the_file_downloadable(pool: PgPool) {
        let app = TestApp::new(pool.clone());
        let file = app.upload_file("socle.3mf", MODEL).await;
        let piece = create(&app, &json!({ "reference": "SOCLE", "file_id": file })).await;

        // Refuse the deletion only at commit, after the piece row has been removed.
        sqlx::raw_sql(
            "CREATE TABLE retained (piece_id bigint REFERENCES printed_pieces DEFERRABLE INITIALLY DEFERRED);
             INSERT INTO retained SELECT id FROM printed_pieces",
        )
        .execute(&pool)
        .await
        .unwrap();

        let (status, _) = app.delete(&format!("/api/printed-pieces/{}", piece["id"])).await;

        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);

        let (status, _, content) = app
            .send(
                Request::get(format!("/api/files/{file}/content"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await;

        assert_eq!((status, content.as_slice()), (StatusCode::OK, MODEL));
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn a_delete_waiting_for_a_replacement_keeps_both_files(pool: PgPool) {
        let app = TestApp::new(pool.clone());
        let file = app.upload_file("socle.3mf", MODEL).await;

        create(&app, &json!({ "reference": "ORIGINAL", "file_id": file })).await;

        for (target, previous) in [("piece", &Value::Null), ("piece", &file), ("version", &file)] {
            let piece = create(&app, &json!({ "reference": target, "file_id": previous })).await;
            let version = &piece["current_version"]["id"];
            let replacement = app.upload_file("replacement.3mf", b"v2").await;
            let mut transaction = pool.begin().await.unwrap();

            sqlx::query("UPDATE printed_piece_versions SET file_id = $1 WHERE id = $2")
                .bind(replacement.as_i64().unwrap())
                .bind(version.as_i64().unwrap())
                .execute(&mut *transaction)
                .await
                .unwrap();

            let uri = format!("/api/printed-pieces/{}", piece["id"]);

            let uri = if target == "piece" {
                uri
            } else {
                format!("{uri}/versions/{version}")
            };

            let commit = async {
                // Commit only once the delete is blocked on this transaction.
                while !sqlx::query_scalar::<_, bool>(
                    "SELECT EXISTS (SELECT FROM pg_locks WHERE NOT granted \
                     AND pg_backend_pid() = ANY(pg_blocking_pids(pid)))",
                )
                .fetch_one(&mut *transaction)
                .await
                .unwrap()
                {
                    tokio::task::yield_now().await;
                }

                transaction.commit().await.unwrap();
            };

            let ((status, _), _) =
                tokio::time::timeout(Duration::from_secs(5), async { tokio::join!(app.delete(&uri), commit) })
                    .await
                    .unwrap();

            assert_eq!(status, StatusCode::NO_CONTENT);
            assert_eq!(app.get(&format!("/api/files/{replacement}")).await.0, StatusCode::OK);

            let (status, _, content) = app
                .send(
                    Request::get(format!("/api/files/{file}/content"))
                        .body(Body::empty())
                        .unwrap(),
                )
                .await;

            assert_eq!((status, content.as_slice()), (StatusCode::OK, MODEL));
        }
    }

    /// Creates the machine model `name`, checking it is created, and returns its identifier.
    async fn create_machine_model(app: &TestApp, name: &str) -> Value {
        let body =
            json!({ "brand": "Bolt Lab", "name": name, "power_consumption": "200", "average_lifetime": "78840000" });

        let (status, model) = app.json("POST", "/api/machine-models", &body).await;

        assert_eq!(status, StatusCode::CREATED, "{model}");

        model["id"].clone()
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn a_piece_has_the_profiles_of_its_current_version_and_the_best_rated_then_fastest(pool: PgPool) {
        let app = TestApp::new(pool);
        let p200 = create_machine_model(&app, "P200").await;
        let k20 = create_machine_model(&app, "K20").await;
        let piece = create(&app, &json!({ "reference": "ORBIT-SOCLE-M" })).await;
        let piece_uri = format!("/api/printed-pieces/{}", piece["id"]);
        let profiles_uri = format!("{piece_uri}/versions/{}/profiles", piece["current_version"]["id"]);

        assert_eq!(
            (&piece["profile_count"], &piece["best_profile"]),
            (&json!(0), &Value::Null)
        );

        // 1 h 24 and 1 h 02, in seconds; 0.4 mm and 0.6 mm, in micrometres.
        let p200_profile = json!({
            "machine_model_id": p200, "nozzle_diameter": "400", "printing_time": "5040", "filament_mass": "70", "quality": 5,
        });

        let k20_profile = json!({
            "machine_model_id": k20, "nozzle_diameter": "600", "printing_time": "3720", "filament_mass": "74", "quality": 4,
        });

        let (status, best) = app.json("POST", &profiles_uri, &p200_profile).await;

        assert_eq!(status, StatusCode::CREATED, "{best}");
        assert_eq!(
            best["pieces_per_plate"], 1,
            "a plate holds one piece unless told otherwise"
        );

        let (status, faster) = app.json("POST", &profiles_uri, &k20_profile).await;

        assert_eq!(status, StatusCode::CREATED, "{faster}");

        let (status, duplicate) = app.json("POST", &profiles_uri, &p200_profile).await;

        assert_eq!(status, StatusCode::CONFLICT, "{duplicate}");
        assert_eq!(duplicate["code"], "profile_taken");

        let (_, read) = app.get(&piece_uri).await;
        let (_, list) = app.get("/api/printed-pieces").await;

        assert_eq!(read["profile_count"], 2);
        assert_eq!(read["best_profile"], best, "the best rated wins over the fastest");
        assert_eq!(
            (
                &read["best_profile"]["printing_time"],
                &read["best_profile"]["filament_mass"]
            ),
            (&json!("5040"), &json!("70"))
        );
        assert_eq!(list["records"][0], read);

        let faster_uri = format!("{profiles_uri}/{}", faster["id"]);

        let (status, rated) = app
            .json("PATCH", &faster_uri, &json!({ "quality": 5, "pieces_per_plate": 4 }))
            .await;

        assert_eq!(status, StatusCode::OK, "{rated}");
        assert_eq!(rated["pieces_per_plate"], 4);
        assert_eq!(
            app.get(&piece_uri).await.1["best_profile"],
            rated,
            "among the best rated, the fastest wins"
        );

        let (status, listed) = app.get(&profiles_uri).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(listed, json!([best, rated]));

        add_version(&app, &piece_uri, &json!({})).await;

        let (_, blank) = app.get(&piece_uri).await;

        assert_eq!(
            (&blank["profile_count"], &blank["best_profile"]),
            (&json!(0), &Value::Null),
            "the profiles counted are the current version's"
        );

        let (status, _) = app.delete(&faster_uri).await;

        assert_eq!(status, StatusCode::NO_CONTENT);
        assert_eq!(app.get(&profiles_uri).await.1, json!([best]));

        let (status, _) = app.delete(&piece_uri).await;

        assert_eq!(status, StatusCode::NO_CONTENT);
        assert_eq!(
            app.get(&profiles_uri).await.0,
            StatusCode::NOT_FOUND,
            "deleting a piece deletes its profiles"
        );
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn a_copy_starts_with_copies_of_the_print_profiles_unless_asked_not_to(pool: PgPool) {
        let app = TestApp::new(pool);
        let p200 = create_machine_model(&app, "P200").await;
        let k20 = create_machine_model(&app, "K20").await;
        let piece = create(&app, &json!({ "reference": "ORBIT-SOCLE-M" })).await;
        let piece_uri = format!("/api/printed-pieces/{}", piece["id"]);
        let first = piece["current_version"]["id"].clone();
        let profiles_uri = |version: &Value| format!("{piece_uri}/versions/{version}/profiles");

        for (machine_model, quality) in [(&p200, 5), (&k20, 4)] {
            let profile = json!({
                "machine_model_id": machine_model, "nozzle_diameter": "400", "printing_time": "5040",
                "filament_mass": "70", "pieces_per_plate": 3, "quality": quality,
            });

            let (status, created) = app.json("POST", &profiles_uri(&first), &profile).await;

            assert_eq!(status, StatusCode::CREATED, "{created}");
        }

        let without_ids = |profiles: &Value| {
            profiles
                .as_array()
                .unwrap()
                .iter()
                .map(|profile| {
                    let mut profile = profile.clone();
                    let profile_fields = profile.as_object_mut().unwrap();

                    profile_fields.remove("id");
                    profile_fields.remove("printed_piece_version_id");

                    profile
                })
                .collect::<Vec<_>>()
        };

        let (_, originals) = app.get(&profiles_uri(&first)).await;
        let copy = add_version(&app, &piece_uri, &json!({ "copy_from": first })).await;
        let (_, copies) = app.get(&profiles_uri(&copy["id"])).await;

        assert_eq!(without_ids(&copies), without_ids(&originals));
        assert_eq!(app.get(&piece_uri).await.1["profile_count"], 2);

        let (status, _) = app
            .delete(&format!("{}/{}", profiles_uri(&copy["id"]), copies[0]["id"]))
            .await;

        assert_eq!(status, StatusCode::NO_CONTENT);
        assert_eq!(
            app.get(&profiles_uri(&first)).await.1,
            originals,
            "removing a copy leaves the version it came from unchanged"
        );

        let without = add_version(
            &app,
            &piece_uri,
            &json!({ "copy_from": first, "copy_print_profiles": false }),
        )
        .await;

        assert_eq!(app.get(&profiles_uri(&without["id"])).await.1, json!([]));
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn a_copy_takes_only_the_parts_asked_for(pool: PgPool) {
        let app = TestApp::new(pool);
        let p200 = create_machine_model(&app, "P200").await;
        let file = app.upload_file("ORBIT-SOCLE-M.3mf", MODEL).await;

        let piece = create(
            &app,
            &json!({ "reference": "ORBIT-SOCLE-M", "description": "Socle", "file_id": file }),
        )
        .await;

        let piece_uri = format!("/api/printed-pieces/{}", piece["id"]);
        let first = piece["current_version"]["id"].clone();
        let profiles_uri = |version: &Value| format!("{piece_uri}/versions/{version}/profiles");

        let profile = json!({
            "machine_model_id": p200, "nozzle_diameter": "400", "printing_time": "5040", "filament_mass": "70",
            "quality": 5,
        });

        assert_eq!(
            app.json("POST", &profiles_uri(&first), &profile).await.0,
            StatusCode::CREATED
        );

        let profiles_only = add_version(
            &app,
            &piece_uri,
            &json!({ "copy_from": first, "copy_description": false, "copy_file": false }),
        )
        .await;

        assert_eq!(
            (&profiles_only["description"], &profiles_only["file_id"]),
            (&Value::Null, &Value::Null)
        );
        assert_eq!(
            app.get(&profiles_uri(&profiles_only["id"]))
                .await
                .1
                .as_array()
                .unwrap()
                .len(),
            1
        );

        let file_only = add_version(
            &app,
            &piece_uri,
            &json!({ "copy_from": first, "copy_description": false, "copy_print_profiles": false }),
        )
        .await;

        assert_eq!(file_only["description"], Value::Null);
        assert_ne!(file_only["file_id"], Value::Null);
        assert_eq!(app.get(&profiles_uri(&file_only["id"])).await.1, json!([]));
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn a_machine_model_lists_its_print_profiles_by_piece_and_version(pool: PgPool) {
        let app = TestApp::new(pool);
        let p200 = create_machine_model(&app, "P200").await;
        let k20 = create_machine_model(&app, "K20").await;
        let socle = create(&app, &json!({ "reference": "ORBIT-SOCLE-M" })).await;
        let shade = create(&app, &json!({ "reference": "ORBIT-ABAT-JOUR" })).await;
        let socle_uri = format!("/api/printed-pieces/{}", socle["id"]);
        let second = add_version(&app, &socle_uri, &json!({})).await;

        let profile = |machine_model: &Value| {
            json!({
                "machine_model_id": machine_model, "nozzle_diameter": "400", "printing_time": "5040",
                "filament_mass": "70", "quality": 5,
            })
        };

        for version in [&second["id"], &socle["current_version"]["id"]] {
            let uri = format!("{socle_uri}/versions/{version}/profiles");

            assert_eq!(app.json("POST", &uri, &profile(&p200)).await.0, StatusCode::CREATED);
        }

        let shade_uri = format!(
            "/api/printed-pieces/{}/versions/{}/profiles",
            shade["id"], shade["current_version"]["id"]
        );

        assert_eq!(
            app.json("POST", &shade_uri, &profile(&p200)).await.0,
            StatusCode::CREATED
        );
        assert_eq!(
            app.json("POST", &shade_uri, &profile(&k20)).await.0,
            StatusCode::CREATED
        );

        let (status, listed) = app.get(&format!("/api/machine-models/{p200}/print-profiles")).await;

        let named: Vec<_> = listed
            .as_array()
            .unwrap()
            .iter()
            .map(|item| json!([item["printed_piece_reference"], item["version_number"]]))
            .collect();

        assert_eq!(status, StatusCode::OK, "{listed}");
        assert_eq!(
            named,
            [
                json!(["ORBIT-ABAT-JOUR", 1]),
                json!(["ORBIT-SOCLE-M", 1]),
                json!(["ORBIT-SOCLE-M", 2])
            ]
        );
        assert_eq!(
            app.get(&format!("/api/machine-models/{k20}/print-profiles"))
                .await
                .1
                .as_array()
                .unwrap()
                .len(),
            1
        );
        assert_eq!(
            app.get("/api/machine-models/0/print-profiles").await.0,
            StatusCode::NOT_FOUND
        );

        let (status, _) = app.delete(&format!("/api/machine-models/{p200}")).await;

        assert_eq!(status, StatusCode::NO_CONTENT);
        assert_eq!(app.get(&shade_uri).await.1.as_array().unwrap().len(), 1);
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn profiles_reject_invalid_values_and_other_pieces_versions(pool: PgPool) {
        let app = TestApp::new(pool);
        let p200 = create_machine_model(&app, "P200").await;
        let socle = create(&app, &json!({ "reference": "ORBIT-SOCLE-M" })).await;
        let abat_jour = create(&app, &json!({ "reference": "ORBIT-ABAT-JOUR-M" })).await;

        let profiles_uri = format!(
            "/api/printed-pieces/{}/versions/{}/profiles",
            socle["id"], socle["current_version"]["id"]
        );

        let profile = |quality: Value| json!({ "machine_model_id": p200, "nozzle_diameter": "400", "printing_time": "5040", "filament_mass": "70", "quality": quality });

        for body in [
            profile(json!(0)),
            profile(json!(6)),
            profile(json!("5")),
            profile(Value::Null),
        ] {
            let (status, error) = app.json("POST", &profiles_uri, &body).await;

            assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
            assert_eq!(error["code"], "invalid_input", "{body}");
        }

        let unknown_model = json!({
            "machine_model_id": 999_999, "nozzle_diameter": "400", "printing_time": "5040", "filament_mass": "70", "quality": 3,
        });

        let (status, error) = app.json("POST", &profiles_uri, &unknown_model).await;

        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(error["code"], "unknown_reference");

        let other_version_uri = format!(
            "/api/printed-pieces/{}/versions/{}/profiles",
            abat_jour["id"], socle["current_version"]["id"]
        );

        for (status, error) in [
            app.get(&other_version_uri).await,
            app.json("POST", &other_version_uri, &profile(json!(5))).await,
        ] {
            assert_eq!(
                status,
                StatusCode::NOT_FOUND,
                "a version is reached through its own piece"
            );
            assert_eq!(error["code"], "not_found");
        }

        let (_, created) = app.json("POST", &profiles_uri, &profile(json!(5))).await;
        let other_uri = format!("{other_version_uri}/{}", created["id"]);

        for (status, error) in [
            app.json("PATCH", &other_uri, &json!({ "quality": 1 })).await,
            app.delete(&other_uri).await,
        ] {
            assert_eq!(
                status,
                StatusCode::NOT_FOUND,
                "a profile is reached through its own piece and version"
            );
            assert_eq!(error["code"], "not_found");
        }

        assert_eq!(app.get(&profiles_uri).await.1, json!([created]));
    }
}
