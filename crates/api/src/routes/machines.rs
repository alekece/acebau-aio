//! The machines, each of a machine model and running in an environment, with what an hour of printing on each costs.

use acebau_database::{
    Connection, Database, Expanded, Record, Validated,
    models::{LifetimeStatus, Machine, MachineFilter, MachineId, MachinePatch, Settings},
};
use acebau_unit::{PricePerTime, Scalar};
use axum::{extract::State, http::StatusCode};
use serde::Serialize;

use crate::{json::Json, path::Path, query::Query, response::ErrorResponse, routes::crud};

/// A machine with its figures, calculated each time it is read, never entered.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, utoipa::ToSchema)]
pub struct MachineResponse {
    pub id: MachineId,
    #[serde(flatten)]
    pub machine: Machine,
    /// What an hour of printing on it costs, excluding VAT; null when too large to be calculated.
    #[schema(required = true)]
    pub hourly_cost: Option<PricePerTime>,
    /// The share of its machine model's average lifetime it has printed, above 1 past it; null when too large to be
    /// calculated.
    #[schema(required = true)]
    pub lifetime_used: Option<Scalar>,
    pub lifetime: LifetimeStatus,
}

impl MachineResponse {
    /// The figures of `machine`, calculated with `settings`.
    pub fn new(machine: Record<Expanded<Machine>>, settings: &Settings) -> Self {
        Self {
            hourly_cost: machine
                .hourly_cost(settings.overhead_rate)
                .and_then(|cost| cost.carried())
                .ok(),
            lifetime_used: machine.lifetime_used().ok(),
            lifetime: machine.lifetime_status(settings.lifetime_warning),
            id: machine.id,
            machine: machine.data.entity,
        }
    }
}

/// Lists the machines, ordered by nickname: every one, or only those of a machine model, in an environment, or both.
#[utoipa::path(
    get,
    path = "/api/machines",
    tag = "machines",
    params(MachineFilter),
    responses(
        (status = OK, description = "The machines, ordered by nickname", body = Vec<MachineResponse>),
        (status = UNPROCESSABLE_ENTITY, description = "A query parameter is malformed", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn list_machines(
    State(mut database): State<Database>,
    Query(filter): Query<MachineFilter>,
) -> Result<Json<Vec<MachineResponse>>, ErrorResponse> {
    let machines = database.repository::<Expanded<Machine>>().find(filter).await?;
    let settings = database.singleton::<Settings>().fetch().await?;

    Ok(Json(
        machines
            .into_iter()
            .map(|machine| MachineResponse::new(machine, &settings))
            .collect(),
    ))
}

/// Creates a machine, available unless the body sets its state.
#[utoipa::path(
    post,
    path = "/api/machines",
    tag = "machines",
    request_body = Machine,
    responses(
        (status = CREATED, description = "The created machine", body = MachineResponse),
        (status = UNPROCESSABLE_ENTITY, description = "The body is malformed, a value breaks a rule, or the machine model or the environment does not exist", body = ErrorResponse),
        (status = CONFLICT, description = "Another machine has this nickname", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn create_machine(
    State(mut database): State<Database>,
    Json(entity): Json<Validated<Machine>>,
) -> Result<(StatusCode, Json<MachineResponse>), ErrorResponse> {
    let settings = database.singleton::<Settings>().fetch().await?;
    let machine = database.repository::<Machine>().insert_then_expand(&entity).await?;

    Ok((StatusCode::CREATED, Json(MachineResponse::new(machine, &settings))))
}

/// Reads a machine.
#[utoipa::path(
    get,
    path = "/api/machines/{machine_id}",
    tag = "machines",
    params(("machine_id" = MachineId, Path, description = "The machine's identifier")),
    responses(
        (status = OK, description = "The machine", body = MachineResponse),
        (status = NOT_FOUND, description = "No machine has this identifier", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn get_machine(
    State(mut database): State<Database>,
    Path(machine_id): Path<MachineId>,
) -> Result<Json<MachineResponse>, ErrorResponse> {
    let machine = database
        .repository::<Expanded<Machine>>()
        .fetch_by_id(machine_id)
        .await?;
    let settings = database.singleton::<Settings>().fetch().await?;

    Ok(Json(MachineResponse::new(machine, &settings)))
}

/// Changes the fields the body holds and keeps the others. An empty JSON object changes nothing and answers the
/// machine as it is.
#[utoipa::path(
    patch,
    path = "/api/machines/{machine_id}",
    tag = "machines",
    params(("machine_id" = MachineId, Path, description = "The machine's identifier")),
    request_body = MachinePatch,
    responses(
        (status = OK, description = "The machine as saved", body = MachineResponse),
        (status = NOT_FOUND, description = "No machine has this identifier", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "The body is malformed, a value breaks a rule, or the machine model or the environment does not exist", body = ErrorResponse),
        (status = CONFLICT, description = "Another machine has this nickname", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn update_machine(
    State(mut database): State<Database>,
    Path(machine_id): Path<MachineId>,
    Json(patch): Json<MachinePatch>,
) -> Result<Json<MachineResponse>, ErrorResponse> {
    let settings = database.singleton::<Settings>().fetch().await?;
    let machine = database
        .repository::<Machine>()
        .update_then_expand(machine_id, patch)
        .await?;

    Ok(Json(MachineResponse::new(machine, &settings)))
}

/// Deletes a machine for good.
#[utoipa::path(
    delete,
    path = "/api/machines/{machine_id}",
    tag = "machines",
    params(("machine_id" = MachineId, Path, description = "The machine's identifier")),
    responses(
        (status = NO_CONTENT, description = "The machine is deleted"),
        (status = NOT_FOUND, description = "No machine has this identifier", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn delete_machine(
    database: State<Database>,
    machine_id: Path<MachineId>,
) -> Result<StatusCode, ErrorResponse> {
    crud::delete::<Machine>(database, machine_id).await
}

#[cfg(test)]
mod tests {
    use axum::http::StatusCode;
    use serde_json::{Value, json};
    use sqlx::PgPool;

    use crate::testing::TestApp;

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
        json!({ "brand": "Brand", "name": name, "power_consumption": "200", "average_lifetime": "78840000" })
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
        let bambi = machine(" Bambi ", &machine_model_id, &environment_id);
        let created = create(&app, "/api/machines", &bambi).await;

        assert_eq!(created["nickname"], "Bambi");
        assert_eq!(created["machine_model_id"], machine_model_id);
        assert_eq!(created["purchase_price"], "549");
        assert_eq!(created["additional_parts"], Value::Null);
        assert_eq!(created["nozzle_diameter"], "400");
        assert_eq!(created["purchase_date"], Value::Null);
        assert_eq!(
            created["state"], "available",
            "a machine created without a state is available"
        );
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
        let mut model = machine_model("Model");
        let mut place = environment("Place");

        model["power_consumption"] = json!("110");
        model["maintenance_cost"] = json!("55");
        place["electricity_price"] = json!("0.21");
        place["fixed_costs"] = json!("5400");

        let machine_model_id = create(&app, "/api/machine-models", &model).await["id"].clone();
        let environment = create(&app, "/api/environments", &place).await;
        let mut bought = machine("First", &machine_model_id, &environment["id"]);

        bought["additional_parts"] = json!("45");

        let first = create(&app, "/api/machines", &bought).await;
        let first_uri = format!("/api/machines/{}", first["id"]);

        assert_eq!(first["hourly_cost"], "1.8498630072");

        bought["nickname"] = json!("Second");

        let second = create(&app, "/api/machines", &bought).await;

        assert_eq!(second["hourly_cost"], "0.9692367841");

        let (_, read) = app.get(&first_uri).await;

        assert_eq!(read["hourly_cost"], "0.9692367841", "both share the fixed costs");
        let shared_hourly_cost = read["hourly_cost"].clone();

        let piece = create(&app, "/api/printed-pieces", &json!({ "reference": "PIECE" })).await;
        let piece_version = &piece["current_version"];
        let profiles_uri = format!(
            "/api/printed-pieces/{}/versions/{}/profiles",
            piece["id"], piece_version["id"]
        );

        create(
            &app,
            &profiles_uri,
            &json!({
                "machine_model_id": machine_model_id,
                "nozzle_diameter": "400",
                "printing_time": "3600",
                "filament_mass": "1",
                "quality": 3,
            }),
        )
        .await;

        let filament = create(
            &app,
            "/api/filaments",
            &json!({
                "brand": "Maker",
                "kind": { "name": "PLA" },
                "colour": "Neutral",
                "shade": "#aaaaaa",
            }),
        )
        .await;
        let supplier = create(&app, "/api/suppliers", &json!({ "name": "Supplier" })).await;

        create(
            &app,
            &format!("/api/filaments/{}/offers", filament["id"]),
            &json!({ "supplier_id": supplier["id"], "lot_price": "20" }),
        )
        .await;

        let (variant_uri, [product, version, _]) = app.create_variant("Product").await;
        let version_uri = format!("/api/products/{}/versions/{}", product["id"], version["id"]);
        let (status, changed) = app
            .json("PATCH", &version_uri, &json!({ "environment_id": environment["id"] }))
            .await;

        assert_eq!(status, StatusCode::OK, "{changed}");
        create(
            &app,
            &format!("{variant_uri}/recipe-lines"),
            &json!({
                "kind": "printed_piece",
                "printed_piece_id": piece["id"],
                "filament_id": filament["id"],
                "count": 1,
            }),
        )
        .await;

        let cost_uri = format!("{variant_uri}/cost");
        let (status, cost) = app.get(&cost_uri).await;

        assert_eq!(status, StatusCode::OK, "{cost}");

        let second_uri = format!("/api/machines/{}", second["id"]);

        for state in ["maintenance", "broken"] {
            let (status, changed) = app.json("PATCH", &second_uri, &json!({ "state": state })).await;

            assert_eq!(status, StatusCode::OK, "{changed}");
            assert_eq!(
                app.get(&first_uri).await.1["hourly_cost"],
                shared_hourly_cost,
                "a {state} machine still shares fixed costs"
            );
            assert_eq!(
                app.get(&cost_uri).await.1,
                cost,
                "a {state} machine still shares fixed costs with a variant's printer"
            );
        }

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
    async fn machine_figures_use_the_stored_settings(pool: PgPool) {
        let app = TestApp::new(pool);
        let settings = json!({ "overhead_rate": "1", "lifetime_warning": "0.5" });
        let (status, _) = app.json("PATCH", "/api/settings", &settings).await;

        assert_eq!(status, StatusCode::OK);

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

            // 1 kW at 0.5 €/kWh, increased by 100 %.
            assert_eq!(created["hourly_cost"], "1", "{printed}");
            assert_eq!(created["lifetime_used"], lifetime_used, "{printed}");
            assert_eq!(created["lifetime"], lifetime, "{printed}");
        }
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn a_machine_state_is_created_and_changed_like_its_other_fields(pool: PgPool) {
        let app = TestApp::new(pool);
        let (machine_model_id, environment_id) = create_machine_model_and_environment(&app, "A").await;
        let mut bambi = machine("Bambi", &machine_model_id, &environment_id);

        bambi["state"] = json!("maintenance");

        let created = create(&app, "/api/machines", &bambi).await;
        let uri = format!("/api/machines/{}", created["id"]);

        assert_eq!(created["state"], "maintenance");

        let (status, changed) = app.json("PATCH", &uri, &json!({ "state": "broken" })).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(changed["state"], "broken");
        assert_eq!(changed["nickname"], "Bambi", "fields left out keep their value");
        assert_eq!(changed["hourly_cost"], created["hourly_cost"]);

        for invalid in [json!("lost"), json!("Broken"), json!(null)] {
            let patch = json!({ "state": invalid });
            let (status, error) = app.json("PATCH", &uri, &patch).await;

            assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{patch}");
            assert_eq!(error["code"], "invalid_input", "{patch}");
        }

        let (_, read) = app.get(&uri).await;

        assert_eq!(read, changed, "a rejected state changes nothing");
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
    async fn a_machine_write_whose_answer_cannot_be_read_writes_nothing(pool: PgPool) {
        let app = TestApp::new(pool.clone());
        let (machine_model_id, environment_id) = create_machine_model_and_environment(&app, "A").await;

        // A stored name that is blank cannot be read back, so the environment of the answer fails to read.
        let unreadable: i64 = sqlx::query_scalar(
            "INSERT INTO environments (name, electricity_price, usage, labour_rate) \
             VALUES (' ', 0.2, 0.5, 20) RETURNING id",
        )
        .fetch_one(&pool)
        .await
        .unwrap();

        let unreadable_machine = machine("Lost", &machine_model_id, &json!(unreadable));
        let (status, error) = app.json("POST", "/api/machines", &unreadable_machine).await;

        assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(error["code"], "unavailable");
        let machines: i64 = sqlx::query_scalar("SELECT count(*) FROM machines")
            .fetch_one(&pool)
            .await
            .unwrap();

        assert_eq!(machines, 0, "nothing is created");

        let created = create(
            &app,
            "/api/machines",
            &machine("Bambi", &machine_model_id, &environment_id),
        )
        .await;
        let uri = format!("/api/machines/{}", created["id"]);
        let (status, _) = app.json("PATCH", &uri, &json!({ "environment_id": unreadable })).await;

        assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);

        let (_, read) = app.get(&uri).await;

        assert_eq!(read, created, "nothing is changed");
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
    async fn deleting_a_machine_model_or_an_environment_deletes_its_machines(pool: PgPool) {
        let app = TestApp::new(pool);
        let (machine_model_id, environment_id) = create_machine_model_and_environment(&app, "A").await;
        let (other_machine_model_id, other_environment_id) = create_machine_model_and_environment(&app, "B").await;

        for body in [
            machine("Of model A in A", &machine_model_id, &environment_id),
            machine("Of model B in A", &other_machine_model_id, &environment_id),
            machine("Of model A in B", &machine_model_id, &other_environment_id),
            machine("Of model B in B", &other_machine_model_id, &other_environment_id),
        ] {
            create(&app, "/api/machines", &body).await;
        }

        let (status, _) = app.delete(&format!("/api/machine-models/{machine_model_id}")).await;

        assert_eq!(status, StatusCode::NO_CONTENT);
        assert_eq!(
            nicknames(&app, "/api/machines").await,
            ["Of model B in A", "Of model B in B"]
        );

        let (status, _) = app.delete(&format!("/api/environments/{environment_id}")).await;

        assert_eq!(status, StatusCode::NO_CONTENT);
        assert_eq!(nicknames(&app, "/api/machines").await, ["Of model B in B"]);
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn unknown_machines_are_not_found(pool: PgPool) {
        let app = TestApp::new(pool);

        for uri in ["/api/machines/1", "/api/machines/unknown"] {
            let (get_status, get_error) = app.get(uri).await;
            let (patch_status, patch_error) = app.json("PATCH", uri, &json!({})).await;
            let (delete_status, delete_error) = app.delete(uri).await;

            for (status, error) in [
                (get_status, get_error),
                (patch_status, patch_error),
                (delete_status, delete_error),
            ] {
                assert_eq!(status, StatusCode::NOT_FOUND, "{uri}");
                assert_eq!(error["code"], "not_found", "{uri}");
            }
        }
    }
}
