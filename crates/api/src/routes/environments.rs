//! The environments machines run in.

use acebau_database::{ConfirmedMachines, Database, Record, Repository};
use acebau_machines::Environment;
use axum::{extract::State, http::StatusCode};

use crate::{
    extract::{Json, Path},
    response::ErrorResponse,
};

/// A stored environment, named for the OpenAPI attributes, which only take generic types they can compose.
type EnvironmentRecord = Record<Environment>;

/// Lists every environment, ordered by name.
#[utoipa::path(
    get,
    path = "/api/environments",
    tag = "environments",
    responses(
        (status = OK, description = "Every environment, ordered by name", body = Vec<EnvironmentRecord>),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn list_environments(
    State(database): State<Database>,
) -> Result<Json<Vec<Record<Environment>>>, ErrorResponse> {
    Ok(Json(Repository::<Environment>::fetch_all(&database).await?))
}

/// Creates an environment.
#[utoipa::path(
    post,
    path = "/api/environments",
    tag = "environments",
    request_body = Environment,
    responses(
        (status = CREATED, description = "The created environment", body = EnvironmentRecord),
        (status = UNPROCESSABLE_ENTITY, description = "The body is malformed or a value breaks a rule", body = ErrorResponse),
        (status = CONFLICT, description = "Another environment has this name", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn create_environment(
    State(database): State<Database>,
    Json(environment): Json<Environment>,
) -> Result<(StatusCode, Json<Record<Environment>>), ErrorResponse> {
    Ok((StatusCode::CREATED, Json(database.insert(&environment).await?)))
}

/// Reads an environment.
#[utoipa::path(
    get,
    path = "/api/environments/{id}",
    tag = "environments",
    params(("id" = i64, Path, description = "The environment's identifier")),
    responses(
        (status = OK, description = "The environment", body = EnvironmentRecord),
        (status = NOT_FOUND, description = "No environment has this identifier", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn get_environment(
    State(database): State<Database>,
    Path(id): Path<i64>,
) -> Result<Json<Record<Environment>>, ErrorResponse> {
    Ok(Json(Repository::<Environment>::fetch_by_id(&database, id).await?))
}

/// Replaces every field of an environment.
#[utoipa::path(
    put,
    path = "/api/environments/{id}",
    tag = "environments",
    params(("id" = i64, Path, description = "The environment's identifier")),
    request_body = Environment,
    responses(
        (status = OK, description = "The environment as saved", body = EnvironmentRecord),
        (status = NOT_FOUND, description = "No environment has this identifier", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "The body is malformed or a value breaks a rule", body = ErrorResponse),
        (status = CONFLICT, description = "Another environment has this name", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn replace_environment(
    State(database): State<Database>,
    Path(id): Path<i64>,
    Json(environment): Json<Environment>,
) -> Result<Json<Record<Environment>>, ErrorResponse> {
    Ok(Json(database.update(id, &environment).await?))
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
    Path(id): Path<i64>,
    Json(confirmed): Json<ConfirmedMachines>,
) -> Result<StatusCode, ErrorResponse> {
    database.delete_with_machines::<Environment>(id, &confirmed).await?;

    Ok(StatusCode::NO_CONTENT)
}
