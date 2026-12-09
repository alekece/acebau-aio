//! The machines, each of a machine model and running in an environment, with what an hour of printing on each costs.

use std::{
    collections::{BTreeSet, HashMap},
    num::NonZeroU32,
};

use acebau_core::{LifetimeStatus, MachineInputs};
use acebau_database::{
    Database, Error as DatabaseError, Record, Repository, Validated,
    models::{
        Environment, EnvironmentId, Machine, MachineId, MachineModel, MachineModelId, MachinePatch, MachineState,
    },
    types::NonNegative,
};
use acebau_unit::{Fraction, PricePerTime};
use axum::{extract::State, http::StatusCode};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

use crate::{MachineSettings, json::Json, path::Path, query::Query, response::ErrorResponse, routes::crud};

type MachineRecord = Record<Machine>;

/// Which machines to list: every one, or only those of a machine model, in an environment, or both.
#[derive(Debug, Default, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct MachineFilter {
    /// Only the machines of the machine model with this identifier.
    #[param(value_type = Option<i64>)]
    machine_model: Option<MachineModelId>,
    /// Only the machines in the environment with this identifier.
    #[param(value_type = Option<i64>)]
    environment: Option<EnvironmentId>,
}

/// The machines a deletion of their machine model or environment was confirmed with.
#[derive(Debug, Default, Deserialize, ToSchema)]
pub struct ConfirmedMachines {
    /// The identifiers of every machine shown as deleted with it; empty when none was.
    #[schema(value_type = Vec<i64>)]
    pub machines: BTreeSet<MachineId>,
}

/// The new state of a machine.
#[derive(Debug, Deserialize, ToSchema)]
pub struct MachineStateChange {
    pub state: MachineState,
}

/// A machine as it is shown: its record and its figures, calculated each time it is read, never entered.
#[derive(Debug, Serialize, ToSchema)]
pub struct MachineView {
    #[serde(flatten)]
    #[schema(value_type = MachineRecord)]
    pub record: MachineRecord,
    /// Whether it can print; only its own route changes it.
    pub state: MachineState,
    /// What an hour of printing on it costs, excluding VAT; null when too large to be calculated.
    #[schema(required = true)]
    pub hourly_cost: Option<PricePerTime>,
    /// The share of its machine model's average lifetime it has printed, above 1 past it; null when too large to be
    /// calculated.
    #[schema(required = true)]
    pub lifetime_used: Option<Fraction>,
    pub lifetime: LifetimeStatus,
}

impl MachineView {
    /// The machine `record` in `state`, of `machine_model` in `environment`, shared by `machines_in_environment`
    /// machines, with its figures calculated with `settings`.
    fn new(
        record: Record<Machine>,
        state: MachineState,
        machine_model: &MachineModel,
        environment: &Environment,
        machines_in_environment: NonZeroU32,
        settings: MachineSettings,
    ) -> Self {
        let machine = &record.data;

        let inputs = MachineInputs {
            purchase_price: machine.purchase_price.get(),
            additional_parts: machine.additional_parts.map(NonNegative::get).unwrap_or_default(),
            printed_time: machine.printed_time.get(),
            power_consumption: machine_model.power_consumption.get(),
            average_lifetime: machine_model.average_lifetime.get(),
            maintenance_cost: machine_model.maintenance_cost.map(NonNegative::get).unwrap_or_default(),
            electricity_price: environment.electricity_price.get(),
            usage: environment.usage.get(),
            fixed_costs: environment.fixed_costs.map(NonNegative::get).unwrap_or_default(),
            machines_in_environment,
        };

        Self {
            hourly_cost: inputs.hourly_cost(settings.overhead_factor).ok(),
            lifetime_used: inputs.lifetime_used().ok(),
            lifetime: inputs.lifetime_status(settings.lifetime_warning),
            record,
            state,
        }
    }

    /// The machines `filter` keeps, ordered by nickname, with their figures calculated with `settings`.
    async fn fetch(
        database: &Database,
        settings: MachineSettings,
        filter: impl Fn(&Record<Machine>) -> bool,
    ) -> Result<Vec<Self>, DatabaseError> {
        let (machines, machine_models, environments) = database.fetch_machines_with_owners().await?;

        let machine_models: HashMap<MachineModelId, MachineModel> = machine_models
            .into_iter()
            .map(|record| (record.id, record.data))
            .collect();

        let environments: HashMap<EnvironmentId, Environment> = environments
            .into_iter()
            .map(|record| (record.id, record.data))
            .collect();

        let mut machines_in_environments = HashMap::<EnvironmentId, u32>::new();

        for (machine, _) in &machines {
            *machines_in_environments.entry(machine.data.environment_id).or_default() += 1;
        }

        // Read in one snapshot, every machine's machine model and environment are present.
        let views = machines
            .into_iter()
            .filter(|(record, _)| filter(record))
            .filter_map(|(record, state)| {
                let machine_model = machine_models.get(&record.data.machine_model_id)?;
                let environment = environments.get(&record.data.environment_id)?;

                let machines_in_environment = machines_in_environments
                    .get(&record.data.environment_id)
                    .copied()
                    .and_then(NonZeroU32::new)?;

                Some(Self::new(
                    record,
                    state,
                    machine_model,
                    environment,
                    machines_in_environment,
                    settings,
                ))
            })
            .collect();

        Ok(views)
    }

    /// The machine `id` with its figures calculated with `settings`. Fails as not found when it does not exist.
    async fn fetch_one(database: &Database, settings: MachineSettings, id: MachineId) -> Result<Self, ErrorResponse> {
        Self::fetch(database, settings, |record| record.id == id)
            .await?
            .pop()
            .ok_or_else(ErrorResponse::not_found)
    }
}

/// Lists the machines, ordered by nickname: every one, or only those of a machine model, in an environment, or both.
#[utoipa::path(
    get,
    path = "/api/machines",
    tag = "machines",
    params(MachineFilter),
    responses(
        (status = OK, description = "The machines, ordered by nickname", body = Vec<MachineView>),
        (status = UNPROCESSABLE_ENTITY, description = "A query parameter is malformed", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn list_machines(
    State(database): State<Database>,
    State(settings): State<MachineSettings>,
    Query(filter): Query<MachineFilter>,
) -> Result<Json<Vec<MachineView>>, ErrorResponse> {
    let views = MachineView::fetch(&database, settings, |record| {
        filter
            .machine_model
            .is_none_or(|machine_model| record.data.machine_model_id == machine_model)
            && filter
                .environment
                .is_none_or(|environment| record.data.environment_id == environment)
    })
    .await?;

    Ok(Json(views))
}

/// Creates a machine, available.
#[utoipa::path(
    post,
    path = "/api/machines",
    tag = "machines",
    request_body = Machine,
    responses(
        (status = CREATED, description = "The created machine", body = MachineView),
        (status = UNPROCESSABLE_ENTITY, description = "The body is malformed, a value breaks a rule, or the machine model or the environment does not exist", body = ErrorResponse),
        (status = CONFLICT, description = "Another machine has this nickname", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn create_machine(
    State(database): State<Database>,
    State(settings): State<MachineSettings>,
    Json(entity): Json<Validated<Machine>>,
) -> Result<(StatusCode, Json<MachineView>), ErrorResponse> {
    let record = Repository::<Machine>::insert(&database, &entity).await?;
    let view = MachineView::fetch_one(&database, settings, record.id).await?;

    Ok((StatusCode::CREATED, Json(view)))
}

/// Reads a machine.
#[utoipa::path(
    get,
    path = "/api/machines/{id}",
    tag = "machines",
    params(("id" = i64, Path, description = "The machine's identifier")),
    responses(
        (status = OK, description = "The machine", body = MachineView),
        (status = NOT_FOUND, description = "No machine has this identifier", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn get_machine(
    State(database): State<Database>,
    State(settings): State<MachineSettings>,
    Path(id): Path<MachineId>,
) -> Result<Json<MachineView>, ErrorResponse> {
    Ok(Json(MachineView::fetch_one(&database, settings, id).await?))
}

/// Changes the fields the body holds and keeps the others; its state changes only through its own route. An empty
/// body changes nothing and answers the machine as it is.
#[utoipa::path(
    patch,
    path = "/api/machines/{id}",
    tag = "machines",
    params(("id" = i64, Path, description = "The machine's identifier")),
    request_body = MachinePatch,
    responses(
        (status = OK, description = "The machine as saved", body = MachineView),
        (status = NOT_FOUND, description = "No machine has this identifier", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "The body is malformed, a value breaks a rule, or the machine model or the environment does not exist", body = ErrorResponse),
        (status = CONFLICT, description = "Another machine has this nickname", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn update_machine(
    State(database): State<Database>,
    State(settings): State<MachineSettings>,
    Path(id): Path<MachineId>,
    Json(patch): Json<MachinePatch>,
) -> Result<Json<MachineView>, ErrorResponse> {
    Repository::<Machine>::update(&database, id, patch).await?;

    Ok(Json(MachineView::fetch_one(&database, settings, id).await?))
}

/// Changes only the state of a machine.
#[utoipa::path(
    put,
    path = "/api/machines/{id}/state",
    tag = "machines",
    params(("id" = i64, Path, description = "The machine's identifier")),
    request_body = MachineStateChange,
    responses(
        (status = OK, description = "The machine as saved, with its figures", body = MachineView),
        (status = NOT_FOUND, description = "No machine has this identifier", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "The body does not hold a state", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn change_machine_state(
    State(database): State<Database>,
    State(settings): State<MachineSettings>,
    Path(id): Path<MachineId>,
    Json(change): Json<MachineStateChange>,
) -> Result<Json<MachineView>, ErrorResponse> {
    database.update_machine_state(id, change.state).await?;

    Ok(Json(MachineView::fetch_one(&database, settings, id).await?))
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
pub async fn delete_machine(database: State<Database>, id: Path<MachineId>) -> Result<StatusCode, ErrorResponse> {
    crud::delete::<Machine>(database, id).await
}

#[cfg(test)]
mod tests {
    use axum::http::StatusCode;
    use serde_json::{Value, json};
    use sqlx::PgPool;

    use crate::{MachineSettings, test::TestApp};

    /// A valid machine body nicknamed `nickname`, of the machine model `machine_model_id` in the environment `environment_id`,
    /// without its optional additional parts and purchase date.
    fn machine(nickname: &str, machine_model_id: &Value, environment_id: &Value) -> Value {
        json!({
            "nickname": nickname,
            "machine_model_id": machine_model_id,
            "environment_id": environment_id,
            "purchase_price": "549",
            "nozzle_diameter": "400",
            "printed_time": "0",
        })
    }

    /// A valid machine model body named `name`.
    fn machine_model(name: &str) -> Value {
        json!({ "brand": "Brand", "name": name, "power_consumption": "200", "average_lifetime": "21900" })
    }

    /// A valid environment body named `name`.
    fn environment(name: &str) -> Value {
        json!({ "name": name, "electricity_price": "0.2016", "usage": "0.35", "labour_rate": "20" })
    }

    /// Creates the record `body` at `uri`, checking it is created, and returns it.
    async fn create(app: &TestApp, uri: &str, body: &Value) -> Value {
        let (status, created) = app.json("POST", uri, body).await;

        assert_eq!(status, StatusCode::CREATED, "{created}");

        created
    }

    /// Creates a machine model and an environment named `name`, and returns their identifiers.
    async fn create_machine_model_and_environment(app: &TestApp, name: &str) -> (Value, Value) {
        let machine_model = create(app, "/api/machine-models", &machine_model(name)).await;
        let environment = create(app, "/api/environments", &environment(name)).await;

        (machine_model["id"].clone(), environment["id"].clone())
    }

    /// The nicknames of the machines listed at `uri`, in order.
    async fn nicknames(app: &TestApp, uri: &str) -> Vec<Value> {
        let (status, list) = app.get(uri).await;

        assert_eq!(status, StatusCode::OK, "{list}");

        list.as_array()
            .unwrap()
            .iter()
            .map(|item| item["nickname"].clone())
            .collect()
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn machines_are_created_listed_read_updated_and_deleted(pool: PgPool) {
        let app = TestApp::new(pool);
        let (machine_model_id, environment_id) = create_machine_model_and_environment(&app, "A").await;
        let (other_machine_model_id, other_environment_id) = create_machine_model_and_environment(&app, "B").await;
        let mut bambi = machine(" Bambi ", &machine_model_id, &environment_id);

        bambi["state"] = json!("broken");

        let created = create(&app, "/api/machines", &bambi).await;

        assert_eq!(created["nickname"], "Bambi");
        assert_eq!(created["machine_model_id"], machine_model_id);
        assert_eq!(created["purchase_price"], "549");
        assert_eq!(created["additional_parts"], Value::Null);
        assert_eq!(created["nozzle_diameter"], "400");
        assert_eq!(created["purchase_date"], Value::Null);
        assert_eq!(created["state"], "available", "a new machine is available");
        assert_eq!(created["lifetime_used"], "0");
        assert_eq!(created["lifetime"], "sound");
        assert!(created["hourly_cost"].is_string(), "{created}");

        for body in [
            machine("Krakken", &other_machine_model_id, &environment_id),
            machine("Vieille", &machine_model_id, &other_environment_id),
        ] {
            create(&app, "/api/machines", &body).await;
        }

        assert_eq!(nicknames(&app, "/api/machines").await, ["Bambi", "Krakken", "Vieille"]);
        assert_eq!(
            nicknames(&app, &format!("/api/machines?machine_model={machine_model_id}")).await,
            ["Bambi", "Vieille"]
        );
        assert_eq!(
            nicknames(&app, &format!("/api/machines?environment={environment_id}")).await,
            ["Bambi", "Krakken"]
        );
        assert_eq!(
            nicknames(
                &app,
                &format!("/api/machines?machine_model={machine_model_id}&environment={environment_id}")
            )
            .await,
            ["Bambi"]
        );

        let uri = format!("/api/machines/{}", created["id"]);

        let changes = json!({
            "machine_model_id": other_machine_model_id,
            "additional_parts": "45",
            "purchase_date": "2025-03-14",
            "printed_time": "8000.5",
        });

        let (status, updated) = app.json("PATCH", &uri, &changes).await;

        assert_eq!(status, StatusCode::OK, "{updated}");
        assert_eq!(updated["nickname"], "Bambi", "a field left out keeps its value");
        assert_eq!(updated["machine_model_id"], other_machine_model_id);
        assert_eq!(updated["environment_id"], environment_id);
        assert_eq!(updated["additional_parts"], "45");
        assert_eq!(updated["purchase_date"], "2025-03-14");
        assert_eq!(updated["printed_time"], "8000.5");

        let (status, read) = app.get(&uri).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(read, updated);

        let cleared = json!({ "purchase_date": null, "additional_parts": null });
        let (status, cleared) = app.json("PATCH", &uri, &cleared).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(cleared["purchase_date"], Value::Null, "null forgets the purchase date");
        assert_eq!(cleared["additional_parts"], Value::Null);
        assert_eq!(cleared["printed_time"], "8000.5");

        let (status, unchanged) = app.json("PATCH", &uri, &json!({})).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(unchanged, cleared, "an empty body changes nothing");

        let (status, body) = app.delete(&uri).await;

        assert_eq!(status, StatusCode::NO_CONTENT);
        assert_eq!(body, Value::Null);

        let (status, body) = app.get(&uri).await;

        assert_eq!(status, StatusCode::NOT_FOUND);
        assert_eq!(body["code"], "not_found");
        assert_eq!(nicknames(&app, "/api/machines").await, ["Krakken", "Vieille"]);
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn machines_cost_their_electricity_amortization_and_share_of_fixed_costs(pool: PgPool) {
        let app = TestApp::new(pool);
        let mut p1s = machine_model("P1S");
        let mut lorient = environment("Local Lorient");

        p1s["power_consumption"] = json!("110");
        p1s["maintenance_cost"] = json!("55");
        lorient["electricity_price"] = json!("0.21");
        lorient["fixed_costs"] = json!("5400");

        let machine_model_id = create(&app, "/api/machine-models", &p1s).await["id"].clone();
        let environment = create(&app, "/api/environments", &lorient).await;
        let mut bought = machine("Bambi", &machine_model_id, &environment["id"]);

        bought["additional_parts"] = json!("45");

        let first = create(&app, "/api/machines", &bought).await;
        let first_uri = format!("/api/machines/{}", first["id"]);

        assert_eq!(first["hourly_cost"], "1.8498630072");

        bought["nickname"] = json!("Bambo");

        let second = create(&app, "/api/machines", &bought).await;

        assert_eq!(second["hourly_cost"], "0.9692367841");

        let (_, read) = app.get(&first_uri).await;

        assert_eq!(read["hourly_cost"], "0.9692367841", "both share the fixed costs");

        let uri = format!("/api/environments/{}", environment["id"]);
        let (status, _) = app.json("PATCH", &uri, &json!({ "fixed_costs": null })).await;

        assert_eq!(status, StatusCode::OK);

        let (_, read) = app.get(&first_uri).await;

        assert_eq!(read["hourly_cost"], "0.088610561", "a changed price changes the cost");

        app.json("PATCH", &uri, &json!({ "fixed_costs": "5400" })).await;
        app.delete(&format!("/api/machines/{}", second["id"])).await;

        let (_, read) = app.get(&first_uri).await;

        assert_eq!(
            read["hourly_cost"], "1.8498630072",
            "the remaining machine bears every fixed cost"
        );
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn machine_figures_use_the_configured_settings(pool: PgPool) {
        let settings = MachineSettings {
            overhead_factor: "2".parse().unwrap(),
            lifetime_warning: "0.5".parse().unwrap(),
        };
        let app = TestApp::with_settings(pool, settings);
        let mut cheap = machine_model("Cheap");
        let mut free = environment("Free");

        cheap["power_consumption"] = json!("1000");
        cheap["average_lifetime"] = json!("1000");
        free["electricity_price"] = json!("0.5");

        let machine_model_id = create(&app, "/api/machine-models", &cheap).await["id"].clone();
        let environment_id = create(&app, "/api/environments", &free).await["id"].clone();
        let mut used = machine("Used", &machine_model_id, &environment_id);

        used["purchase_price"] = json!("0");

        for (printed, lifetime_used, lifetime) in [
            ("499", "0.499", "sound"),
            ("500", "0.5", "ageing"),
            ("1000", "1", "worn_out"),
            ("1250", "1.25", "worn_out"),
        ] {
            used["nickname"] = json!(format!("Used {printed}"));
            used["printed_time"] = json!(printed);

            let created = create(&app, "/api/machines", &used).await;

            // 1 kW at 0.5 €/kWh, doubled.
            assert_eq!(created["hourly_cost"], "1", "{printed}");
            assert_eq!(created["lifetime_used"], lifetime_used, "{printed}");
            assert_eq!(created["lifetime"], lifetime, "{printed}");
        }
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn only_the_state_route_changes_a_machine_state(pool: PgPool) {
        let app = TestApp::new(pool);
        let (machine_model_id, environment_id) = create_machine_model_and_environment(&app, "A").await;
        let created = create(
            &app,
            "/api/machines",
            &machine("Bambi", &machine_model_id, &environment_id),
        )
        .await;
        let uri = format!("/api/machines/{}", created["id"]);
        let state_uri = format!("{uri}/state");

        let (status, changed) = app.json("PUT", &state_uri, &json!({ "state": "broken" })).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(changed["state"], "broken");
        assert_eq!(changed["nickname"], "Bambi");
        assert_eq!(
            changed["hourly_cost"], created["hourly_cost"],
            "the answer is the whole machine"
        );

        let renamed = json!({ "nickname": "Bambo", "state": "available" });
        let (status, updated) = app.json("PATCH", &uri, &renamed).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(updated["nickname"], "Bambo");
        assert_eq!(updated["state"], "broken", "a change of fields keeps the state");

        for invalid in [
            json!({ "state": "lost" }),
            json!({ "state": "Broken" }),
            json!({ "state": null }),
            json!("broken"),
            json!({}),
        ] {
            let (status, error) = app.json("PUT", &state_uri, &invalid).await;

            assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{invalid}");
            assert_eq!(error["code"], "invalid_input", "{invalid}");
        }

        let (status, maintained) = app.json("PUT", &state_uri, &json!({ "state": "maintenance" })).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(maintained["state"], "maintenance");

        let (_, read) = app.get(&uri).await;

        assert_eq!(read, maintained);
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn invalid_machines_are_rejected(pool: PgPool) {
        let app = TestApp::new(pool);
        let (machine_model_id, environment_id) = create_machine_model_and_environment(&app, "A").await;
        let invalid_values = [
            ("nickname", json!(" "), "invalid_input"),
            ("nickname", json!("Bam\u{0}bi"), "invalid_input"),
            ("machine_model_id", json!(999), "unknown_reference"),
            ("machine_model_id", json!("1"), "invalid_input"),
            ("environment_id", json!(999), "unknown_reference"),
            ("purchase_price", json!("-1"), "invalid_input"),
            ("purchase_price", json!(549), "invalid_input"),
            ("additional_parts", json!("-0.01"), "invalid_input"),
            ("nozzle_diameter", json!("0"), "invalid_input"),
            (
                "nozzle_diameter",
                json!("1.00000000000000000000000000001"),
                "invalid_input",
            ),
            ("purchase_date", json!("2025-02-30"), "invalid_input"),
            ("printed_time", json!("-1"), "invalid_input"),
        ];

        for (field, value, code) in
            invalid_values
                .iter()
                .cloned()
                .chain([("printed_time", json!(null), "invalid_input")])
        {
            let mut body = machine("Bambi", &machine_model_id, &environment_id);

            body[field] = value;
            let (status, error) = app.json("POST", "/api/machines", &body).await;

            assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
            assert_eq!(error["code"], code, "{body}");
        }

        assert!(nicknames(&app, "/api/machines").await.is_empty());

        let created = create(
            &app,
            "/api/machines",
            &machine("Bambi", &machine_model_id, &environment_id),
        )
        .await;
        let uri = format!("/api/machines/{}", created["id"]);

        for (field, value, code) in
            invalid_values
                .into_iter()
                .chain([("machine_model_id", json!(null), "invalid_input")])
        {
            let patch = json!({ field: value });
            let (status, error) = app.json("PATCH", &uri, &patch).await;

            assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{patch}");
            assert_eq!(error["code"], code, "{patch}");
        }

        let (_, read) = app.get(&uri).await;

        assert_eq!(read, created, "a rejected patch changes nothing");

        let (status, error) = app.get("/api/machines?machine_model=first").await;

        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(error["code"], "invalid_input");
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn machine_nicknames_are_unique(pool: PgPool) {
        let app = TestApp::new(pool);
        let (machine_model_id, environment_id) = create_machine_model_and_environment(&app, "A").await;
        let created = create(
            &app,
            "/api/machines",
            &machine("Bambi", &machine_model_id, &environment_id),
        )
        .await;
        let other = create(
            &app,
            "/api/machines",
            &machine("Krakken", &machine_model_id, &environment_id),
        )
        .await;

        let spaced_bambi = machine(" Bambi ", &machine_model_id, &environment_id);
        let (status, error) = app.json("POST", "/api/machines", &spaced_bambi).await;

        assert_eq!(status, StatusCode::CONFLICT);
        assert_eq!(error["code"], "name_taken");

        let rename = json!({ "nickname": "Bambi" });
        let (status, error) = app
            .json("PATCH", &format!("/api/machines/{}", other["id"]), &rename)
            .await;

        assert_eq!(status, StatusCode::CONFLICT);
        assert_eq!(error["code"], "name_taken");

        let (status, _) = app
            .json("PATCH", &format!("/api/machines/{}", created["id"]), &rename)
            .await;

        assert_eq!(status, StatusCode::OK, "a machine keeps its own nickname");
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn deleting_a_machine_model_or_an_environment_deletes_its_confirmed_machines(pool: PgPool) {
        let app = TestApp::new(pool);
        let (machine_model_id, environment_id) = create_machine_model_and_environment(&app, "A").await;
        let (other_machine_model_id, other_environment_id) = create_machine_model_and_environment(&app, "B").await;
        let mut ids = Vec::new();

        for body in [
            machine("Of model A in A", &machine_model_id, &environment_id),
            machine("Of model B in A", &other_machine_model_id, &environment_id),
            machine("Of model A in B", &machine_model_id, &other_environment_id),
            machine("Of model B in B", &other_machine_model_id, &other_environment_id),
        ] {
            ids.push(create(&app, "/api/machines", &body).await["id"].clone());
        }

        let uri = format!("/api/machine-models/{machine_model_id}");
        let (status, _) = app.json("DELETE", &uri, &json!({ "machines": [ids[2], ids[0]] })).await;

        assert_eq!(status, StatusCode::NO_CONTENT);
        assert_eq!(
            nicknames(&app, "/api/machines").await,
            ["Of model B in A", "Of model B in B"]
        );

        let uri = format!("/api/environments/{environment_id}");
        let (status, _) = app.json("DELETE", &uri, &json!({ "machines": [ids[1]] })).await;

        assert_eq!(status, StatusCode::NO_CONTENT);
        assert_eq!(nicknames(&app, "/api/machines").await, ["Of model B in B"]);
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn deleting_a_machine_model_or_an_environment_whose_machines_changed_keeps_everything(pool: PgPool) {
        let app = TestApp::new(pool);
        let (machine_model_id, environment_id) = create_machine_model_and_environment(&app, "A").await;
        let (_, other_environment_id) = create_machine_model_and_environment(&app, "B").await;
        let bambi = create(
            &app,
            "/api/machines",
            &machine("Bambi", &machine_model_id, &environment_id),
        )
        .await;
        let elsewhere = machine("Elsewhere", &machine_model_id, &other_environment_id);
        let elsewhere = create(&app, "/api/machines", &elsewhere).await;
        let environment_uri = format!("/api/environments/{environment_id}");
        let model_uri = format!("/api/machine-models/{machine_model_id}");

        for (uri, confirmed) in [
            (&environment_uri, json!([])),
            (&environment_uri, json!([bambi["id"], elsewhere["id"]])),
            (&model_uri, json!([bambi["id"]])),
            (&model_uri, json!([bambi["id"], elsewhere["id"], 999])),
        ] {
            let (status, error) = app.json("DELETE", uri, &json!({ "machines": confirmed })).await;

            assert_eq!(status, StatusCode::CONFLICT, "{uri} {confirmed}");
            assert_eq!(error["code"], "attachments_changed", "{uri} {confirmed}");
        }

        for uri in [&environment_uri, &model_uri] {
            let (status, error) = app.delete(uri).await;

            assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{uri}");
            assert_eq!(error["code"], "invalid_input", "{uri}");

            let (status, _) = app.get(uri).await;

            assert_eq!(status, StatusCode::OK, "{uri} is kept");
        }

        assert_eq!(nicknames(&app, "/api/machines").await, ["Bambi", "Elsewhere"]);
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn unknown_machines_are_not_found(pool: PgPool) {
        let app = TestApp::new(pool);

        for uri in ["/api/machines/1", "/api/machines/unknown"] {
            let state_uri = format!("{uri}/state");
            let (get_status, get_error) = app.get(uri).await;
            let (patch_status, patch_error) = app.json("PATCH", uri, &json!({})).await;
            let (state_status, state_error) = app.json("PUT", &state_uri, &json!({ "state": "broken" })).await;
            let (delete_status, delete_error) = app.delete(uri).await;

            for (status, error) in [
                (get_status, get_error),
                (patch_status, patch_error),
                (state_status, state_error),
                (delete_status, delete_error),
            ] {
                assert_eq!(status, StatusCode::NOT_FOUND, "{uri}");
                assert_eq!(error["code"], "not_found", "{uri}");
            }
        }
    }
}
