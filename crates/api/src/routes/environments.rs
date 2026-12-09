//! The environments machines run in.

use acebau_database::{
    Database,
    models::{Environment, EnvironmentId, EnvironmentPatch, Record},
};
use axum::{extract::State, http::StatusCode};

use crate::{json::Json, path::Path, response::ErrorResponse, routes::crud};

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
pub async fn list_environments(database: State<Database>) -> Result<Json<Vec<EnvironmentRecord>>, ErrorResponse> {
    crud::list::<Environment>(database).await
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
    database: State<Database>,
    entity: Json<Environment>,
) -> Result<(StatusCode, Json<EnvironmentRecord>), ErrorResponse> {
    crud::create::<Environment>(database, entity).await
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
    database: State<Database>,
    id: Path<EnvironmentId>,
) -> Result<Json<EnvironmentRecord>, ErrorResponse> {
    crud::get::<Environment>(database, id).await
}

/// Changes the fields the body holds and keeps the others. An empty body changes nothing and answers the
/// environment as it is.
#[utoipa::path(
    patch,
    path = "/api/environments/{id}",
    tag = "environments",
    params(("id" = i64, Path, description = "The environment's identifier")),
    request_body = EnvironmentPatch,
    responses(
        (status = OK, description = "The environment as saved", body = EnvironmentRecord),
        (status = NOT_FOUND, description = "No environment has this identifier", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "The body is malformed or a value breaks a rule", body = ErrorResponse),
        (status = CONFLICT, description = "Another environment has this name", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn update_environment(
    database: State<Database>,
    id: Path<EnvironmentId>,
    patch: Json<EnvironmentPatch>,
) -> Result<Json<EnvironmentRecord>, ErrorResponse> {
    crud::update::<Environment>(database, id, patch).await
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
