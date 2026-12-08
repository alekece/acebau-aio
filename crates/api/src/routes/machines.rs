//! The machines, each of a model and running in an environment, with what an hour of printing on each costs.

use acebau_database::{Database, MachineFilter, Record, Repository};
use acebau_machines::{Machine, MachineReport, MachineSettings, MachineSetup, MachineState};
use axum::{extract::State, http::StatusCode};

use crate::{
    extract::{Json, Path, Query},
    response::ErrorResponse,
};

/// A stored machine as it is shown, named for the OpenAPI attributes, which only take generic types they can compose.
type MachineRecord = Record<MachineReport>;

/// Lists the machines, ordered by nickname: every one, or only those of a model, in an environment, or both.
#[utoipa::path(
    get,
    path = "/api/machines",
    tag = "machines",
    params(MachineFilter),
    responses(
        (status = OK, description = "The machines, ordered by nickname", body = Vec<MachineRecord>),
        (status = UNPROCESSABLE_ENTITY, description = "A query parameter is malformed", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn list_machines(
    State(database): State<Database>,
    State(settings): State<MachineSettings>,
    Query(filter): Query<MachineFilter>,
) -> Result<Json<Vec<Record<MachineReport>>>, ErrorResponse> {
    let machines = database.fetch_machines(filter).await?;

    Ok(Json(
        machines
            .into_iter()
            .map(|machine| machine.map(|setup| setup.report(settings)))
            .collect(),
    ))
}

/// Creates a machine, available.
#[utoipa::path(
    post,
    path = "/api/machines",
    tag = "machines",
    request_body = Machine,
    responses(
        (status = CREATED, description = "The created machine", body = MachineRecord),
        (status = UNPROCESSABLE_ENTITY, description = "The body is malformed, a value breaks a rule, or the model or the environment does not exist", body = ErrorResponse),
        (status = CONFLICT, description = "Another machine has this nickname", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn create_machine(
    State(database): State<Database>,
    State(settings): State<MachineSettings>,
    Json(machine): Json<Machine>,
) -> Result<(StatusCode, Json<Record<MachineReport>>), ErrorResponse> {
    let created = database.insert(&machine).await?;

    Ok((StatusCode::CREATED, Json(created.map(|setup| setup.report(settings)))))
}

/// Reads a machine.
#[utoipa::path(
    get,
    path = "/api/machines/{id}",
    tag = "machines",
    params(("id" = i64, Path, description = "The machine's identifier")),
    responses(
        (status = OK, description = "The machine", body = MachineRecord),
        (status = NOT_FOUND, description = "No machine has this identifier", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn get_machine(
    State(database): State<Database>,
    State(settings): State<MachineSettings>,
    Path(id): Path<i64>,
) -> Result<Json<Record<MachineReport>>, ErrorResponse> {
    let machine = Repository::<Machine, MachineSetup>::fetch_by_id(&database, id).await?;

    Ok(Json(machine.map(|setup| setup.report(settings))))
}

/// Replaces every field of a machine; its state stays as it is.
#[utoipa::path(
    put,
    path = "/api/machines/{id}",
    tag = "machines",
    params(("id" = i64, Path, description = "The machine's identifier")),
    request_body = Machine,
    responses(
        (status = OK, description = "The machine as saved", body = MachineRecord),
        (status = NOT_FOUND, description = "No machine has this identifier", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "The body is malformed, a value breaks a rule, or the model or the environment does not exist", body = ErrorResponse),
        (status = CONFLICT, description = "Another machine has this nickname", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn replace_machine(
    State(database): State<Database>,
    State(settings): State<MachineSettings>,
    Path(id): Path<i64>,
    Json(machine): Json<Machine>,
) -> Result<Json<Record<MachineReport>>, ErrorResponse> {
    let replaced = database.update(id, &machine).await?;

    Ok(Json(replaced.map(|setup| setup.report(settings))))
}

/// Changes only the state of a machine.
#[utoipa::path(
    put,
    path = "/api/machines/{id}/state",
    tag = "machines",
    params(("id" = i64, Path, description = "The machine's identifier")),
    request_body = MachineState,
    responses(
        (status = OK, description = "The machine as saved", body = MachineRecord),
        (status = NOT_FOUND, description = "No machine has this identifier", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "The body is not a state", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn change_machine_state(
    State(database): State<Database>,
    State(settings): State<MachineSettings>,
    Path(id): Path<i64>,
    Json(state): Json<MachineState>,
) -> Result<Json<Record<MachineReport>>, ErrorResponse> {
    let changed = database.update_machine_state(id, state).await?;

    Ok(Json(changed.map(|setup| setup.report(settings))))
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
    Path(id): Path<i64>,
) -> Result<StatusCode, ErrorResponse> {
    Repository::<Machine, MachineSetup>::delete(&database, id).await?;

    Ok(StatusCode::NO_CONTENT)
}
