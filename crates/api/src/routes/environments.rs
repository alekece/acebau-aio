//! The environments machines run in.

use acebau_core::{Environment, EnvironmentChangeset, EnvironmentId, NewEnvironment};
use acebau_database::{Database, Repository};
use axum::{extract::State, http::StatusCode};

use crate::{json::Json, path::Path, response::ErrorResponse, routes::machines::ConfirmedMachines};

/// Lists every environment, ordered by name.
#[utoipa::path(
    get,
    path = "/api/environments",
    tag = "environments",
    responses(
        (status = OK, description = "Every environment, ordered by name", body = Vec<Environment>),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn list_environments(State(database): State<Database>) -> Result<Json<Vec<Environment>>, ErrorResponse> {
    Ok(Json(Repository::<Environment>::fetch_all(&database).await?))
}

/// Creates an environment.
#[utoipa::path(
    post,
    path = "/api/environments",
    tag = "environments",
    request_body = NewEnvironment,
    responses(
        (status = CREATED, description = "The created environment", body = Environment),
        (status = UNPROCESSABLE_ENTITY, description = "The body is malformed or a value breaks a rule", body = ErrorResponse),
        (status = CONFLICT, description = "Another environment has this name", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn create_environment(
    State(database): State<Database>,
    Json(new): Json<NewEnvironment>,
) -> Result<(StatusCode, Json<Environment>), ErrorResponse> {
    Ok((
        StatusCode::CREATED,
        Json(Repository::<Environment>::insert(&database, &new).await?),
    ))
}

/// Reads an environment.
#[utoipa::path(
    get,
    path = "/api/environments/{id}",
    tag = "environments",
    params(("id" = i64, Path, description = "The environment's identifier")),
    responses(
        (status = OK, description = "The environment", body = Environment),
        (status = NOT_FOUND, description = "No environment has this identifier", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn get_environment(
    State(database): State<Database>,
    Path(id): Path<EnvironmentId>,
) -> Result<Json<Environment>, ErrorResponse> {
    Ok(Json(Repository::<Environment>::fetch_by_id(&database, id).await?))
}

/// Changes the fields the body holds and keeps the others. An empty body changes nothing and answers the
/// environment as it is.
#[utoipa::path(
    patch,
    path = "/api/environments/{id}",
    tag = "environments",
    params(("id" = i64, Path, description = "The environment's identifier")),
    request_body = EnvironmentChangeset,
    responses(
        (status = OK, description = "The environment as saved", body = Environment),
        (status = NOT_FOUND, description = "No environment has this identifier", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "The body is malformed or a value breaks a rule", body = ErrorResponse),
        (status = CONFLICT, description = "Another environment has this name", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn update_environment(
    State(database): State<Database>,
    Path(id): Path<EnvironmentId>,
    Json(changeset): Json<EnvironmentChangeset>,
) -> Result<Json<Environment>, ErrorResponse> {
    Ok(Json(
        Repository::<Environment>::update(&database, id, &changeset).await?,
    ))
}

/// Deletes an environment for good, with the machines in it.
///
/// The body lists the machines the deletion was confirmed with; when they are no longer exactly its machines,
/// nothing is deleted.
#[utoipa::path(
    delete,
    path = "/api/environments/{id}",
    tag = "environments",
    params(("id" = i64, Path, description = "The environment's identifier")),
    request_body = ConfirmedMachines,
    responses(
        (status = NO_CONTENT, description = "The environment and its machines are deleted"),
        (status = NOT_FOUND, description = "No environment has this identifier", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "The body is malformed", body = ErrorResponse),
        (status = CONFLICT, description = "Its machines are no longer those the deletion was confirmed with; nothing is deleted", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn delete_environment(
    State(database): State<Database>,
    Path(id): Path<EnvironmentId>,
    Json(confirmed): Json<ConfirmedMachines>,
) -> Result<StatusCode, ErrorResponse> {
    database
        .delete_with_machines::<Environment>(id, &confirmed.machines)
        .await?;

    Ok(StatusCode::NO_CONTENT)
}
