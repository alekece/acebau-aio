//! The environments machines run in.

use acebau_core::{Environment, EnvironmentChangeset, EnvironmentId, NewEnvironment};
use acebau_database::Database;
use axum::{extract::State, http::StatusCode};

use crate::{json::Json, path::Path, response::ErrorResponse, routes::crud};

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
pub async fn list_environments(database: State<Database>) -> Result<Json<Vec<Environment>>, ErrorResponse> {
    crud::list::<Environment>(database).await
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
    database: State<Database>,
    new: Json<NewEnvironment>,
) -> Result<(StatusCode, Json<Environment>), ErrorResponse> {
    crud::create::<Environment>(database, new).await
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
    database: State<Database>,
    id: Path<EnvironmentId>,
) -> Result<Json<Environment>, ErrorResponse> {
    crud::get::<Environment>(database, id).await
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
    database: State<Database>,
    id: Path<EnvironmentId>,
    changeset: Json<EnvironmentChangeset>,
) -> Result<Json<Environment>, ErrorResponse> {
    crud::update::<Environment>(database, id, changeset).await
}

/// Deletes an environment for good.
#[utoipa::path(
    delete,
    path = "/api/environments/{id}",
    tag = "environments",
    params(("id" = i64, Path, description = "The environment's identifier")),
    responses(
        (status = NO_CONTENT, description = "The environment is deleted"),
        (status = NOT_FOUND, description = "No environment has this identifier", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn delete_environment(
    database: State<Database>,
    id: Path<EnvironmentId>,
) -> Result<StatusCode, ErrorResponse> {
    crud::delete::<Environment>(database, id).await
}
