//! The printer models machines are bought as.

use acebau_core::{Model, ModelChangeset, ModelId, NewModel};
use acebau_database::{Database, Repository};
use axum::{extract::State, http::StatusCode};

use crate::{json::Json, path::Path, response::ErrorResponse, routes::machines::ConfirmedMachines};

/// Lists every model, ordered by brand then name.
#[utoipa::path(
    get,
    path = "/api/models",
    tag = "models",
    responses(
        (status = OK, description = "Every model, ordered by brand then name", body = Vec<Model>),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn list_models(State(database): State<Database>) -> Result<Json<Vec<Model>>, ErrorResponse> {
    Ok(Json(Repository::<Model>::fetch_all(&database).await?))
}

/// Creates a model.
#[utoipa::path(
    post,
    path = "/api/models",
    tag = "models",
    request_body = NewModel,
    responses(
        (status = CREATED, description = "The created model", body = Model),
        (status = UNPROCESSABLE_ENTITY, description = "The body is malformed or a value breaks a rule", body = ErrorResponse),
        (status = CONFLICT, description = "Another model has this brand and name", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn create_model(
    State(database): State<Database>,
    Json(new): Json<NewModel>,
) -> Result<(StatusCode, Json<Model>), ErrorResponse> {
    Ok((
        StatusCode::CREATED,
        Json(Repository::<Model>::insert(&database, &new).await?),
    ))
}

/// Reads a model.
#[utoipa::path(
    get,
    path = "/api/models/{id}",
    tag = "models",
    params(("id" = i64, Path, description = "The model's identifier")),
    responses(
        (status = OK, description = "The model", body = Model),
        (status = NOT_FOUND, description = "No model has this identifier", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn get_model(
    State(database): State<Database>,
    Path(id): Path<ModelId>,
) -> Result<Json<Model>, ErrorResponse> {
    Ok(Json(Repository::<Model>::fetch_by_id(&database, id).await?))
}

/// Changes the fields the body holds and keeps the others. An empty body changes nothing and answers the
/// model as it is.
#[utoipa::path(
    patch,
    path = "/api/models/{id}",
    tag = "models",
    params(("id" = i64, Path, description = "The model's identifier")),
    request_body = ModelChangeset,
    responses(
        (status = OK, description = "The model as saved", body = Model),
        (status = NOT_FOUND, description = "No model has this identifier", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "The body is malformed or a value breaks a rule", body = ErrorResponse),
        (status = CONFLICT, description = "Another model has this brand and name", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn update_model(
    State(database): State<Database>,
    Path(id): Path<ModelId>,
    Json(changeset): Json<ModelChangeset>,
) -> Result<Json<Model>, ErrorResponse> {
    Ok(Json(Repository::<Model>::update(&database, id, &changeset).await?))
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
    Path(id): Path<ModelId>,
    Json(confirmed): Json<ConfirmedMachines>,
) -> Result<StatusCode, ErrorResponse> {
    database.delete_with_machines::<Model>(id, &confirmed.machines).await?;

    Ok(StatusCode::NO_CONTENT)
}
