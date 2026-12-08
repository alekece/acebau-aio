//! The printer models machines are bought as.

use acebau_database::{ConfirmedMachines, Database, Record, Repository};
use acebau_machines::Model;
use axum::{extract::State, http::StatusCode};

use crate::{
    extract::{Json, Path},
    response::ErrorResponse,
};

/// A stored model, named for the OpenAPI attributes, which only take generic types they can compose.
type ModelRecord = Record<Model>;

/// Lists every model, ordered by brand then name.
#[utoipa::path(
    get,
    path = "/api/models",
    tag = "models",
    responses(
        (status = OK, description = "Every model, ordered by brand then name", body = Vec<ModelRecord>),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn list_models(State(database): State<Database>) -> Result<Json<Vec<Record<Model>>>, ErrorResponse> {
    Ok(Json(Repository::<Model>::fetch_all(&database).await?))
}

/// Creates a model.
#[utoipa::path(
    post,
    path = "/api/models",
    tag = "models",
    request_body = Model,
    responses(
        (status = CREATED, description = "The created model", body = ModelRecord),
        (status = UNPROCESSABLE_ENTITY, description = "The body is malformed or a value breaks a rule", body = ErrorResponse),
        (status = CONFLICT, description = "Another model has this brand and name", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn create_model(
    State(database): State<Database>,
    Json(model): Json<Model>,
) -> Result<(StatusCode, Json<Record<Model>>), ErrorResponse> {
    Ok((StatusCode::CREATED, Json(database.insert(&model).await?)))
}

/// Reads a model.
#[utoipa::path(
    get,
    path = "/api/models/{id}",
    tag = "models",
    params(("id" = i64, Path, description = "The model's identifier")),
    responses(
        (status = OK, description = "The model", body = ModelRecord),
        (status = NOT_FOUND, description = "No model has this identifier", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn get_model(
    State(database): State<Database>,
    Path(id): Path<i64>,
) -> Result<Json<Record<Model>>, ErrorResponse> {
    Ok(Json(Repository::<Model>::fetch_by_id(&database, id).await?))
}

/// Replaces every field of a model.
#[utoipa::path(
    put,
    path = "/api/models/{id}",
    tag = "models",
    params(("id" = i64, Path, description = "The model's identifier")),
    request_body = Model,
    responses(
        (status = OK, description = "The model as saved", body = ModelRecord),
        (status = NOT_FOUND, description = "No model has this identifier", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "The body is malformed or a value breaks a rule", body = ErrorResponse),
        (status = CONFLICT, description = "Another model has this brand and name", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn replace_model(
    State(database): State<Database>,
    Path(id): Path<i64>,
    Json(model): Json<Model>,
) -> Result<Json<Record<Model>>, ErrorResponse> {
    Ok(Json(database.update(id, &model).await?))
}

/// Deletes a model for good, with the machines of it.
///
/// The body lists the machines the deletion was confirmed with; when they are no longer exactly its machines,
/// nothing is deleted.
#[utoipa::path(
    delete,
    path = "/api/models/{id}",
    tag = "models",
    params(("id" = i64, Path, description = "The model's identifier")),
    request_body = ConfirmedMachines,
    responses(
        (status = NO_CONTENT, description = "The model and its machines are deleted"),
        (status = NOT_FOUND, description = "No model has this identifier", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "The body is malformed", body = ErrorResponse),
        (status = CONFLICT, description = "Its machines are no longer those the deletion was confirmed with; nothing is deleted", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn delete_model(
    State(database): State<Database>,
    Path(id): Path<i64>,
    Json(confirmed): Json<ConfirmedMachines>,
) -> Result<StatusCode, ErrorResponse> {
    database.delete_with_machines::<Model>(id, &confirmed).await?;

    Ok(StatusCode::NO_CONTENT)
}
