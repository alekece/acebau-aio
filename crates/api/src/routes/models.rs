//! The printer models machines are bought as.

use acebau_database::Database;
use acebau_machines::{ModelError, ModelFields};
use acebau_unit::{Power, PricePerYear, Time};
use axum::{Json, extract::State, http::StatusCode};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::{extract, response::ErrorResponse};

/// A model's fields, as sent to create or replace one. Quantities are exact decimal strings, excluding VAT.
#[derive(Debug, Deserialize, ToSchema)]
pub struct ModelInput {
    /// Not blank; surrounding spaces are dropped.
    brand: String,
    /// Not blank, and unique among the brand's models; surrounding spaces are dropped.
    name: String,
    /// Average power while printing, in watts, above 0.
    power: Power,
    /// Printing time a machine of this model is expected to last, in seconds, above 0: 78840000 for 21 900 h.
    lifetime: Time,
    /// Yearly maintenance, in euros per year, at least 0; 0 when omitted.
    #[serde(default)]
    maintenance: PricePerYear,
}

impl TryFrom<ModelInput> for ModelFields {
    type Error = ModelError;

    fn try_from(input: ModelInput) -> Result<Self, Self::Error> {
        Self::new(
            &input.brand,
            &input.name,
            input.power,
            input.lifetime,
            input.maintenance,
        )
    }
}

/// A printer model machines are bought as, such as the Bambu Lab H2D. Quantities are exact decimal strings,
/// excluding VAT.
#[derive(Debug, Serialize, ToSchema)]
pub struct Model {
    id: i64,
    brand: String,
    name: String,
    /// Average power while printing, in watts.
    power: Power,
    /// Printing time a machine of this model is expected to last, in seconds.
    lifetime: Time,
    /// Yearly maintenance, in euros per year.
    maintenance: PricePerYear,
}

impl From<acebau_machines::Model> for Model {
    fn from(model: acebau_machines::Model) -> Self {
        let fields = model.fields;

        Self {
            id: model.id,
            brand: fields.brand().to_owned(),
            name: fields.name().to_owned(),
            power: fields.power(),
            lifetime: fields.lifetime(),
            maintenance: fields.maintenance(),
        }
    }
}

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
    let models = database.models().await?;

    Ok(Json(models.into_iter().map(Model::from).collect()))
}

/// Creates a model.
#[utoipa::path(
    post,
    path = "/api/models",
    tag = "models",
    request_body = ModelInput,
    responses(
        (status = CREATED, description = "The created model", body = Model),
        (status = UNPROCESSABLE_ENTITY, description = "The body is malformed or a value breaks a rule", body = ErrorResponse),
        (status = CONFLICT, description = "Another model has this brand and name", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn create_model(
    State(database): State<Database>,
    extract::Json(input): extract::Json<ModelInput>,
) -> Result<(StatusCode, Json<Model>), ErrorResponse> {
    let fields = ModelFields::try_from(input)?;
    let model = database.create_model(&fields).await?;

    Ok((StatusCode::CREATED, Json(model.into())))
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
    extract::Path(id): extract::Path<i64>,
) -> Result<Json<Model>, ErrorResponse> {
    let model = database.model(id).await?.ok_or_else(ErrorResponse::not_found)?;

    Ok(Json(model.into()))
}

/// Replaces every field of a model.
#[utoipa::path(
    put,
    path = "/api/models/{id}",
    tag = "models",
    params(("id" = i64, Path, description = "The model's identifier")),
    request_body = ModelInput,
    responses(
        (status = OK, description = "The model as saved", body = Model),
        (status = NOT_FOUND, description = "No model has this identifier", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "The body is malformed or a value breaks a rule", body = ErrorResponse),
        (status = CONFLICT, description = "Another model has this brand and name", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn replace_model(
    State(database): State<Database>,
    extract::Path(id): extract::Path<i64>,
    extract::Json(input): extract::Json<ModelInput>,
) -> Result<Json<Model>, ErrorResponse> {
    let fields = ModelFields::try_from(input)?;

    let model = database
        .replace_model(id, &fields)
        .await?
        .ok_or_else(ErrorResponse::not_found)?;

    Ok(Json(model.into()))
}

/// Deletes a model for good.
#[utoipa::path(
    delete,
    path = "/api/models/{id}",
    tag = "models",
    params(("id" = i64, Path, description = "The model's identifier")),
    responses(
        (status = NO_CONTENT, description = "The model is deleted"),
        (status = NOT_FOUND, description = "No model has this identifier", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn delete_model(
    State(database): State<Database>,
    extract::Path(id): extract::Path<i64>,
) -> Result<StatusCode, ErrorResponse> {
    if !database.delete_model(id).await? {
        return Err(ErrorResponse::not_found());
    }

    Ok(StatusCode::NO_CONTENT)
}
