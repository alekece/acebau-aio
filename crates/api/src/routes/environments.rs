//! The environments machines run in.

use acebau_database::Database;
use acebau_machines::{EnvironmentError, EnvironmentFields};
use acebau_unit::{Fraction, PricePerEnergy, PricePerHour, PricePerYear};
use axum::{Json, extract::State, http::StatusCode};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::{extract, response::ErrorResponse};

/// An environment's fields, as sent to create or replace one. Quantities are exact decimal strings, excluding VAT.
#[derive(Debug, Deserialize, ToSchema)]
pub struct EnvironmentInput {
    /// Unique among environments, and not blank; surrounding spaces are dropped.
    name: String,
    /// In euros per kilowatt-hour, at least 0.
    #[schema(value_type = String, format = "decimal", example = "0.18")]
    electricity_price: PricePerEnergy,
    /// Share of the time its machines are expected to print, above 0 and at most 1: 0.35 for 35 %.
    #[schema(value_type = String, format = "decimal", example = "0.35")]
    utilization: Fraction,
    /// In euros per year, at least 0; 0 when omitted.
    #[serde(default)]
    #[schema(value_type = String, format = "decimal", example = "5400")]
    fixed_costs: PricePerYear,
    /// In euros per hour, at least 0.
    #[schema(value_type = String, format = "decimal", example = "20")]
    labour_rate: PricePerHour,
}

impl TryFrom<EnvironmentInput> for EnvironmentFields {
    type Error = EnvironmentError;

    fn try_from(input: EnvironmentInput) -> Result<Self, Self::Error> {
        Self::new(
            &input.name,
            input.electricity_price,
            input.utilization,
            input.fixed_costs,
            input.labour_rate,
        )
    }
}

/// A place machines run in, such as the home workshop. Quantities are exact decimal strings, excluding VAT.
#[derive(Debug, Serialize, ToSchema)]
pub struct Environment {
    id: i64,
    name: String,
    /// In euros per kilowatt-hour.
    #[schema(value_type = String, format = "decimal", example = "0.18")]
    electricity_price: PricePerEnergy,
    /// Share of the time its machines are expected to print: 0.35 for 35 %.
    #[schema(value_type = String, format = "decimal", example = "0.35")]
    utilization: Fraction,
    /// In euros per year.
    #[schema(value_type = String, format = "decimal", example = "5400")]
    fixed_costs: PricePerYear,
    /// In euros per hour.
    #[schema(value_type = String, format = "decimal", example = "20")]
    labour_rate: PricePerHour,
}

impl From<acebau_machines::Environment> for Environment {
    fn from(environment: acebau_machines::Environment) -> Self {
        let fields = environment.fields;

        Self {
            id: environment.id,
            name: fields.name().to_owned(),
            electricity_price: fields.electricity_price(),
            utilization: fields.utilization(),
            fixed_costs: fields.fixed_costs(),
            labour_rate: fields.labour_rate(),
        }
    }
}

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
    let environments = database.environments().await?;

    Ok(Json(environments.into_iter().map(Environment::from).collect()))
}

/// Creates an environment.
#[utoipa::path(
    post,
    path = "/api/environments",
    tag = "environments",
    request_body = EnvironmentInput,
    responses(
        (status = CREATED, description = "The created environment", body = Environment),
        (status = UNPROCESSABLE_ENTITY, description = "The body is malformed or a value breaks a rule", body = ErrorResponse),
        (status = CONFLICT, description = "Another environment has this name", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn create_environment(
    State(database): State<Database>,
    extract::Json(input): extract::Json<EnvironmentInput>,
) -> Result<(StatusCode, Json<Environment>), ErrorResponse> {
    let fields = EnvironmentFields::try_from(input)?;
    let environment = database.create_environment(&fields).await?;

    Ok((StatusCode::CREATED, Json(environment.into())))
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
    extract::Path(id): extract::Path<i64>,
) -> Result<Json<Environment>, ErrorResponse> {
    let environment = database.environment(id).await?.ok_or_else(ErrorResponse::not_found)?;

    Ok(Json(environment.into()))
}

/// Replaces every field of an environment.
#[utoipa::path(
    put,
    path = "/api/environments/{id}",
    tag = "environments",
    params(("id" = i64, Path, description = "The environment's identifier")),
    request_body = EnvironmentInput,
    responses(
        (status = OK, description = "The environment as saved", body = Environment),
        (status = NOT_FOUND, description = "No environment has this identifier", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "The body is malformed or a value breaks a rule", body = ErrorResponse),
        (status = CONFLICT, description = "Another environment has this name", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn replace_environment(
    State(database): State<Database>,
    extract::Path(id): extract::Path<i64>,
    extract::Json(input): extract::Json<EnvironmentInput>,
) -> Result<Json<Environment>, ErrorResponse> {
    let fields = EnvironmentFields::try_from(input)?;

    let environment = database
        .replace_environment(id, &fields)
        .await?
        .ok_or_else(ErrorResponse::not_found)?;

    Ok(Json(environment.into()))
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
    State(database): State<Database>,
    extract::Path(id): extract::Path<i64>,
) -> Result<StatusCode, ErrorResponse> {
    if !database.delete_environment(id).await? {
        return Err(ErrorResponse::not_found());
    }

    Ok(StatusCode::NO_CONTENT)
}
