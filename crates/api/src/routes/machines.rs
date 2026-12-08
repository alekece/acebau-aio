//! The machines, each of a model and running in an environment, with what an hour of printing on each costs.

use std::collections::BTreeSet;

use acebau_core::{
    EnvironmentId, Machine, MachineChangeset, MachineId, MachineReport, MachineSettings, MachineState, ModelId,
    NewMachine,
};
use acebau_database::{Database, Repository};
use axum::{extract::State, http::StatusCode};
use serde::Deserialize;
use utoipa::{IntoParams, ToSchema};

use crate::{json::Json, path::Path, query::Query, response::ErrorResponse};

/// Which machines to list: every one, or only those of a model, in an environment, or both.
#[derive(Debug, Default, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct MachineFilter {
    /// Only the machines of the model with this identifier.
    #[param(value_type = Option<i64>)]
    model: Option<ModelId>,
    /// Only the machines in the environment with this identifier.
    #[param(value_type = Option<i64>)]
    environment: Option<EnvironmentId>,
}

/// The machines a deletion of their model or environment was confirmed with.
#[derive(Debug, Default, Deserialize, ToSchema)]
pub struct ConfirmedMachines {
    /// The identifiers of every machine shown as deleted with it; empty when none was.
    #[schema(value_type = Vec<i64>)]
    pub machines: BTreeSet<MachineId>,
}

/// Lists the machines, ordered by nickname: every one, or only those of a model, in an environment, or both.
#[utoipa::path(
    get,
    path = "/api/machines",
    tag = "machines",
    params(MachineFilter),
    responses(
        (status = OK, description = "The machines, ordered by nickname", body = Vec<MachineReport>),
        (status = UNPROCESSABLE_ENTITY, description = "A query parameter is malformed", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn list_machines(
    State(database): State<Database>,
    State(settings): State<MachineSettings>,
    Query(filter): Query<MachineFilter>,
) -> Result<Json<Vec<MachineReport>>, ErrorResponse> {
    let setups = database.fetch_machine_setups(filter.model, filter.environment).await?;

    Ok(Json(setups.into_iter().map(|setup| setup.report(settings)).collect()))
}

/// Creates a machine, available.
#[utoipa::path(
    post,
    path = "/api/machines",
    tag = "machines",
    request_body = NewMachine,
    responses(
        (status = CREATED, description = "The created machine", body = MachineReport),
        (status = UNPROCESSABLE_ENTITY, description = "The body is malformed, a value breaks a rule, or the model or the environment does not exist", body = ErrorResponse),
        (status = CONFLICT, description = "Another machine has this nickname", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn create_machine(
    State(database): State<Database>,
    State(settings): State<MachineSettings>,
    Json(new): Json<NewMachine>,
) -> Result<(StatusCode, Json<MachineReport>), ErrorResponse> {
    let created = Repository::<Machine>::insert(&database, &new).await?;
    let setup = database.fetch_machine_setup(created.id).await?;

    Ok((StatusCode::CREATED, Json(setup.report(settings))))
}

/// Reads a machine.
#[utoipa::path(
    get,
    path = "/api/machines/{id}",
    tag = "machines",
    params(("id" = i64, Path, description = "The machine's identifier")),
    responses(
        (status = OK, description = "The machine", body = MachineReport),
        (status = NOT_FOUND, description = "No machine has this identifier", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn get_machine(
    State(database): State<Database>,
    State(settings): State<MachineSettings>,
    Path(id): Path<MachineId>,
) -> Result<Json<MachineReport>, ErrorResponse> {
    Ok(Json(database.fetch_machine_setup(id).await?.report(settings)))
}

/// Changes the fields the body holds and keeps the others; its state changes only through its own route. An empty
/// body changes nothing and answers the machine as it is.
#[utoipa::path(
    patch,
    path = "/api/machines/{id}",
    tag = "machines",
    params(("id" = i64, Path, description = "The machine's identifier")),
    request_body = MachineChangeset,
    responses(
        (status = OK, description = "The machine as saved", body = MachineReport),
        (status = NOT_FOUND, description = "No machine has this identifier", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "The body is malformed, a value breaks a rule, or the model or the environment does not exist", body = ErrorResponse),
        (status = CONFLICT, description = "Another machine has this nickname", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn update_machine(
    State(database): State<Database>,
    State(settings): State<MachineSettings>,
    Path(id): Path<MachineId>,
    Json(changeset): Json<MachineChangeset>,
) -> Result<Json<MachineReport>, ErrorResponse> {
    Repository::<Machine>::update(&database, id, &changeset).await?;

    Ok(Json(database.fetch_machine_setup(id).await?.report(settings)))
}

/// Changes only the state of a machine.
#[utoipa::path(
    put,
    path = "/api/machines/{id}/state",
    tag = "machines",
    params(("id" = i64, Path, description = "The machine's identifier")),
    request_body = MachineState,
    responses(
        (status = OK, description = "The machine as saved", body = MachineReport),
        (status = NOT_FOUND, description = "No machine has this identifier", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "The body is not a state", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn change_machine_state(
    State(database): State<Database>,
    State(settings): State<MachineSettings>,
    Path(id): Path<MachineId>,
    Json(state): Json<MachineState>,
) -> Result<Json<MachineReport>, ErrorResponse> {
    database.update_machine_state(id, state).await?;

    Ok(Json(database.fetch_machine_setup(id).await?.report(settings)))
}

/// Deletes a machine for good.
#[utoipa::path(
    delete,
    path = "/api/machines/{id}",
    tag = "machines",
    params(("id" = i64, Path, description = "The machine's identifier")),
    responses(
        (status = NO_CONTENT, description = "The machine is deleted"),
        (status = NOT_FOUND, description = "No machine has this identifier", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn delete_machine(
    State(database): State<Database>,
    Path(id): Path<MachineId>,
) -> Result<StatusCode, ErrorResponse> {
    Repository::<Machine>::delete(&database, id).await?;

    Ok(StatusCode::NO_CONTENT)
}
