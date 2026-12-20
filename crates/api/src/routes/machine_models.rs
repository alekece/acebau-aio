//! The printer machine models machines are bought as.

use acebau_database::{
    Connection, Database, DeletionImpact, IsolationLevel, Page, PageQuery, Record, Validated,
    models::{MachineModel, MachineModelId, MachineModelPatch},
    views::{MachineModelPrintProfile, MachineModelPrintProfileFilter},
};
use axum::{extract::State, http::StatusCode};

use crate::{
    json::Json,
    path::Path,
    query::{Query, Replacement},
    response::ErrorResponse,
};

type MachineModelRecord = Record<MachineModel>;
type MachineModelPage = Page<Record<MachineModel>>;

/// Lists every model, or a page of them with how many there are, ordered by brand then name.
#[utoipa::path(
    get,
    path = "/api/machine-models",
    tag = "machine-models",
    params(PageQuery),
    responses(
        (status = OK, description = "The models or a page of them, ordered by brand then name, with how many there are", body = MachineModelPage),
        (status = UNPROCESSABLE_ENTITY, description = "A query parameter is malformed, or an offset comes without a limit", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn list_machine_models(
    State(mut database): State<Database>,
    Query(query): Query<PageQuery>,
) -> Result<Json<MachineModelPage>, ErrorResponse> {
    Ok(Json(database.repository::<MachineModel>().fetch_page(query).await?))
}

/// Creates a model.
#[utoipa::path(
    post,
    path = "/api/machine-models",
    tag = "machine-models",
    request_body = MachineModel,
    responses(
        (status = CREATED, description = "The created model", body = MachineModelRecord),
        (status = UNPROCESSABLE_ENTITY, description = "The body is malformed or a value breaks a rule", body = ErrorResponse),
        (status = CONFLICT, description = "Another model has this brand and name", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn create_machine_model(
    State(mut database): State<Database>,
    Json(entity): Json<Validated<MachineModel>>,
) -> Result<(StatusCode, Json<MachineModelRecord>), ErrorResponse> {
    let record = database.repository::<MachineModel>().insert(&entity).await?;

    Ok((StatusCode::CREATED, Json(record)))
}

/// Reads a model.
#[utoipa::path(
    get,
    path = "/api/machine-models/{machine_model_id}",
    tag = "machine-models",
    params(("machine_model_id" = MachineModelId, Path, description = "The model's identifier")),
    responses(
        (status = OK, description = "The model", body = MachineModelRecord),
        (status = NOT_FOUND, description = "No model has this identifier", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn get_machine_model(
    State(mut database): State<Database>,
    Path(machine_model_id): Path<MachineModelId>,
) -> Result<Json<MachineModelRecord>, ErrorResponse> {
    let record = database
        .repository::<MachineModel>()
        .fetch_by_id(machine_model_id)
        .await?;

    Ok(Json(record))
}

/// Changes the fields the body holds and keeps the others. An empty JSON object changes nothing and answers the
/// model as it is.
#[utoipa::path(
    patch,
    path = "/api/machine-models/{machine_model_id}",
    tag = "machine-models",
    params(("machine_model_id" = MachineModelId, Path, description = "The model's identifier")),
    request_body = MachineModelPatch,
    responses(
        (status = OK, description = "The model as saved", body = MachineModelRecord),
        (status = NOT_FOUND, description = "No model has this identifier", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "The body is malformed or a value breaks a rule", body = ErrorResponse),
        (status = CONFLICT, description = "Another model has this brand and name", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn update_machine_model(
    State(mut database): State<Database>,
    Path(machine_model_id): Path<MachineModelId>,
    Json(patch): Json<MachineModelPatch>,
) -> Result<Json<MachineModelRecord>, ErrorResponse> {
    let record = database
        .repository::<MachineModel>()
        .patch(machine_model_id, patch)
        .await?;

    Ok(Json(record))
}

/// Lists what deleting a model deletes with it: its machines and the print profiles for it, each naming
/// `machine_model_id`, which a replacement given to the deletion takes instead.
#[utoipa::path(
    get,
    path = "/api/machine-models/{machine_model_id}/deletion-impact",
    tag = "machine-models",
    params(("machine_model_id" = MachineModelId, Path, description = "The model's identifier")),
    responses(
        (status = OK, description = "What deleting the model deletes with it, by kind then label", body = Vec<DeletionImpact>),
        (status = NOT_FOUND, description = "No model has this identifier", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn get_machine_model_deletion_impact(
    State(mut database): State<Database>,
    Path(machine_model_id): Path<MachineModelId>,
) -> Result<Json<Vec<DeletionImpact>>, ErrorResponse> {
    let impacts = database
        .repository::<MachineModel>()
        .deletion_impact(machine_model_id)
        .await?;

    Ok(Json(impacts))
}

/// Deletes a model for good, with its machines and the print profiles for it, unless a replacement takes them.
#[utoipa::path(
    delete,
    path = "/api/machine-models/{machine_model_id}",
    tag = "machine-models",
    params(
        ("machine_model_id" = MachineModelId, Path, description = "The model's identifier"),
        ("replacement_id" = Option<MachineModelId>, Query, description = "Another model, which the deleted model's machines and print profiles take instead"),
    ),
    responses(
        (status = NO_CONTENT, description = "The model is deleted, its machines and print profiles moved to the replacement or deleted"),
        (status = NOT_FOUND, description = "No model has this identifier", body = ErrorResponse),
        (status = CONFLICT, description = "The listed print profiles are for a piece version and nozzle diameter the replacement has a profile for (`replacement_duplicates`); nothing changes", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "The query is malformed, or the replacement is not another model (`unknown_reference`); nothing changes", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn delete_machine_model(
    State(mut database): State<Database>,
    Path(machine_model_id): Path<MachineModelId>,
    Query(query): Query<Replacement<MachineModelId>>,
) -> Result<StatusCode, ErrorResponse> {
    match query.replacement_id {
        Some(replacement_id) => {
            database
                .repository::<MachineModel>()
                .replace(machine_model_id, replacement_id)
                .await?
        }
        None => database.repository::<MachineModel>().delete(machine_model_id).await?,
    }

    Ok(StatusCode::NO_CONTENT)
}

/// Lists the print profiles of a model, named by printed piece reference and version number, which deleting the model
/// deletes.
#[utoipa::path(
    get,
    path = "/api/machine-models/{machine_model_id}/print-profiles",
    tag = "machine-models",
    params(("machine_model_id" = MachineModelId, Path, description = "The model's identifier")),
    responses(
        (status = OK, description = "The model's print profiles, by printed piece reference then version number", body = Vec<MachineModelPrintProfile>),
        (status = NOT_FOUND, description = "No model has this identifier", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn list_machine_model_print_profiles(
    State(mut database): State<Database>,
    Path(machine_model_id): Path<MachineModelId>,
) -> Result<Json<Vec<MachineModelPrintProfile>>, ErrorResponse> {
    let mut transaction = database.begin_with(IsolationLevel::RepeatableRead).await?;

    transaction
        .repository::<MachineModel>()
        .ensure_exists(machine_model_id)
        .await?;

    let filter = MachineModelPrintProfileFilter {
        machine_model_id: Some(machine_model_id),
    };

    let profiles = transaction.view::<MachineModelPrintProfile>().find(filter).await?;

    transaction.commit().await?;

    Ok(Json(profiles))
}

#[cfg(test)]
mod tests {
    use axum::{
        body::Body,
        http::{Request, StatusCode, header},
    };
    use serde_json::{Value, json};
    use sqlx::PgPool;

    use crate::testing::TestApp;

    /// A valid model body of `brand` named `name`, without its optional maintenance_cost.
    fn model(brand: &str, name: &str) -> Value {
        json!({
            "brand": brand,
            "name": name,
            "power_consumption": "200",
            "average_lifetime": "78840000",
        })
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn machine_models_are_created_listed_read_updated_and_deleted(pool: PgPool) {
        let app = TestApp::new(pool);
        let h500 = model(" Bolt Lab ", " H500 ");

        let (status, created) = app.json("POST", "/api/machine-models", &h500).await;

        assert_eq!(status, StatusCode::CREATED);
        assert_eq!(created["brand"], "Bolt Lab");
        assert_eq!(created["name"], "H500");
        assert_eq!(created["power_consumption"], "200");
        assert_eq!(created["average_lifetime"], "78840000");
        assert_eq!(created["maintenance_cost"], Value::Null);

        for body in [model("Printwell", "M30+"), model("Bolt Lab", "P200")] {
            let (status, _) = app.json("POST", "/api/machine-models", &body).await;

            assert_eq!(status, StatusCode::CREATED);
        }

        let (status, list) = app.get("/api/machine-models").await;

        let names: Vec<_> = list["records"]
            .as_array()
            .unwrap()
            .iter()
            .map(|item| json!([item["brand"], item["name"]]))
            .collect();

        assert_eq!(status, StatusCode::OK);
        assert_eq!(
            names,
            [
                json!(["Bolt Lab", "H500"]),
                json!(["Bolt Lab", "P200"]),
                json!(["Printwell", "M30+"])
            ]
        );

        let uri = format!("/api/machine-models/{}", created["id"]);
        let (status, updated) = app.json("PATCH", &uri, &json!({ "maintenance_cost": "165.50" })).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(updated["maintenance_cost"], "165.50");
        assert_eq!(updated["power_consumption"], "200", "fields left out keep their value");
        assert_eq!(updated["name"], "H500");

        let (status, unchanged) = app.json("PATCH", &uri, &json!({})).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(unchanged, updated, "an absent field changes nothing");

        let (status, cleared) = app.json("PATCH", &uri, &json!({ "maintenance_cost": null })).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(cleared["maintenance_cost"], Value::Null);

        let (status, read) = app.get(&uri).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(read, cleared);

        let (status, body) = app.delete(&uri).await;

        assert_eq!(status, StatusCode::NO_CONTENT);
        assert_eq!(body, Value::Null);

        let (status, body) = app.get(&uri).await;

        assert_eq!(status, StatusCode::NOT_FOUND);
        assert_eq!(body["code"], "not_found");
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn invalid_machine_models_are_rejected_as_invalid_input(pool: PgPool) {
        let app = TestApp::new(pool);

        let invalid_values = [
            ("brand", json!(" ")),
            ("brand", json!("Bolt\u{0}Lab")),
            ("name", json!("")),
            ("name", json!(null)),
            ("power_consumption", json!("0")),
            ("power_consumption", json!(200)),
            ("average_lifetime", json!("-1")),
            ("average_lifetime", json!("1.00000000000000000000000000001")),
            ("maintenance_cost", json!("-0.01")),
        ];

        for (field, value) in &invalid_values {
            let mut body = model("Bolt Lab", "H500");

            body[field] = value.clone();
            let (status, error) = app.json("POST", "/api/machine-models", &body).await;

            assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
            assert_eq!(error["code"], "invalid_input", "{body}");
        }

        let (_, list) = app.get("/api/machine-models").await;

        assert_eq!(list, json!({ "records": [], "total": 0 }));

        let h500 = model("Bolt Lab", "H500");
        let (_, created) = app.json("POST", "/api/machine-models", &h500).await;
        let uri = format!("/api/machine-models/{}", created["id"]);

        for (field, value) in invalid_values {
            let patch = json!({ field: value });
            let (status, error) = app.json("PATCH", &uri, &patch).await;

            assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{patch}");
            assert_eq!(error["code"], "invalid_input", "{patch}");
        }

        let request = Request::patch(&uri)
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(r#"{"power_consumption":"0","power_consumption":"500"}"#))
            .unwrap();

        let (status, _, error) = app.send_json(request).await;

        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(error["code"], "invalid_input");

        let (_, read) = app.get(&uri).await;

        assert_eq!(read, created, "a rejected patch or duplicate field changes nothing");
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn model_brands_and_names_are_unique_together(pool: PgPool) {
        let app = TestApp::new(pool);
        let h500 = model("Bolt Lab", "H500");
        let cubeprint = model("Cubeprint", "H500");
        let (_, created) = app.json("POST", "/api/machine-models", &h500).await;
        let (status, other) = app.json("POST", "/api/machine-models", &cubeprint).await;

        assert_eq!(status, StatusCode::CREATED, "another brand may use the same name");

        let spaced_h500 = model(" Bolt Lab ", " H500 ");
        let (status, error) = app.json("POST", "/api/machine-models", &spaced_h500).await;

        assert_eq!(status, StatusCode::CONFLICT);
        assert_eq!(error["code"], "name_taken");

        let rebrand = json!({ "brand": "Bolt Lab" });
        let uri = format!("/api/machine-models/{}", other["id"]);
        let (status, error) = app.json("PATCH", &uri, &rebrand).await;

        assert_eq!(status, StatusCode::CONFLICT);
        assert_eq!(error["code"], "name_taken");

        let uri = format!("/api/machine-models/{}", created["id"]);
        let (status, _) = app.json("PATCH", &uri, &rebrand).await;

        assert_eq!(status, StatusCode::OK, "a model keeps its own brand and name");
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn unknown_machine_models_are_not_found(pool: PgPool) {
        let app = TestApp::new(pool);

        for uri in ["/api/machine-models/1", "/api/machine-models/unknown"] {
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

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn deleting_a_model_lists_then_deletes_its_machines_and_print_profiles(pool: PgPool) {
        let app = TestApp::new(pool);
        let p200 = app.create("/api/machine-models", &model("Bolt Lab", "P200")).await;
        let a100 = app.create("/api/machine-models", &model("Bolt Lab", "A100")).await;
        let p200_uri = format!("/api/machine-models/{}", p200["id"]);
        let environment = json!({ "name": "Atelier", "electricity_price": "0.2", "usage": "0.5", "labour_rate": "20" });
        let environment = app.create("/api/environments", &environment).await;

        let machine = json!({
            "nickname": "Basil",
            "machine_model_id": p200["id"],
            "environment_id": environment["id"],
            "purchase_price": "549",
            "nozzle_diameter": "400",
            "printed_time": "0",
        });

        let machine = app.create("/api/machines", &machine).await;

        let piece = app
            .create("/api/printed-pieces", &json!({ "reference": "DESK-FOOT" }))
            .await;

        let piece_version = &piece["current_version"]["id"];
        let profiles_uri = format!("/api/printed-pieces/{}/versions/{piece_version}/profiles", piece["id"]);

        let profile = json!({
            "machine_model_id": p200["id"], "nozzle_diameter": "400", "printing_time": "5040", "filament_mass": "70", "quality": 5,
        });

        let profile = app.create(&profiles_uri, &profile).await;

        assert_eq!(
            app.get(&format!("{p200_uri}/deletion-impact")).await,
            (
                StatusCode::OK,
                json!([
                    {
                        "kind": "machine",
                        "id": machine["id"],
                        "label": "Basil",
                        "parents": [],
                        "effect": "deleted",
                        "field": "machine_model_id",
                        "takes": [],
                    },
                    {
                        "kind": "print_profile",
                        "id": profile["id"],
                        "label": "DESK-FOOT v1 · Bolt Lab P200 · 0.4 mm",
                        "parents": [
                            { "kind": "printed_piece", "id": piece["id"] },
                            { "kind": "printed_piece_version", "id": piece_version },
                        ],
                        "effect": "deleted",
                        "field": "machine_model_id",
                        "takes": [],
                    },
                ])
            )
        );
        assert_eq!(
            app.get(&format!("/api/machine-models/{}/deletion-impact", a100["id"]))
                .await,
            (StatusCode::OK, json!([]))
        );
        assert_eq!(app.delete(&p200_uri).await.0, StatusCode::NO_CONTENT);
        assert_eq!(
            app.get(&format!("/api/machines/{}", machine["id"])).await.0,
            StatusCode::NOT_FOUND
        );
        assert_eq!(app.get(&profiles_uri).await, (StatusCode::OK, json!([])));
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn a_replacement_takes_the_machines_and_print_profiles_of_a_deleted_model_unless_they_would_duplicate(
        pool: PgPool,
    ) {
        let app = TestApp::new(pool);
        let p200 = app.create("/api/machine-models", &model("Bolt Lab", "P200")).await;
        let a100 = app.create("/api/machine-models", &model("Bolt Lab", "A100")).await;
        let p200_uri = format!("/api/machine-models/{}", p200["id"]);
        let environment = json!({ "name": "Atelier", "electricity_price": "0.2", "usage": "0.5", "labour_rate": "20" });
        let environment = app.create("/api/environments", &environment).await;

        let machine = json!({
            "nickname": "Basil",
            "machine_model_id": p200["id"],
            "environment_id": environment["id"],
            "purchase_price": "549",
            "nozzle_diameter": "400",
            "printed_time": "0",
        });

        let machine = app.create("/api/machines", &machine).await;

        let piece = app
            .create("/api/printed-pieces", &json!({ "reference": "DESK-FOOT" }))
            .await;

        let piece_version = &piece["current_version"]["id"];
        let profiles_uri = format!("/api/printed-pieces/{}/versions/{piece_version}/profiles", piece["id"]);

        let profile = |model: &Value| {
            json!({
                "machine_model_id": model["id"], "nozzle_diameter": "400", "printing_time": "5040", "filament_mass": "70", "quality": 5,
            })
        };

        let p200_profile = app.create(&profiles_uri, &profile(&p200)).await;
        let a100_profile = app.create(&profiles_uri, &profile(&a100)).await;
        let replaced_uri = format!("{p200_uri}?replacement_id={}", a100["id"]);
        let (status, error) = app.delete(&replaced_uri).await;

        assert_eq!(status, StatusCode::CONFLICT, "{error}");
        assert_eq!(error["code"], "replacement_duplicates");
        assert_eq!(
            error["items"],
            json!([{
                    "kind": "print_profile",
                    "id": p200_profile["id"],
                    "label": "DESK-FOOT v1 · Bolt Lab P200 · 0.4 mm",
                    "parents": [
                        { "kind": "printed_piece", "id": piece["id"] },
                        { "kind": "printed_piece_version", "id": piece_version },
                ],
            }])
        );
        assert_eq!(
            app.get(&p200_uri).await.0,
            StatusCode::OK,
            "a refused replacement changes nothing"
        );
        assert_eq!(
            app.delete(&format!("{profiles_uri}/{}", a100_profile["id"])).await.0,
            StatusCode::NO_CONTENT
        );

        let (status, body) = app.delete(&replaced_uri).await;

        assert_eq!(status, StatusCode::NO_CONTENT, "{body}");
        assert_eq!(app.get(&p200_uri).await.0, StatusCode::NOT_FOUND);
        assert_eq!(
            app.get(&format!("/api/machines/{}", machine["id"])).await.1["machine_model_id"],
            a100["id"]
        );

        let (_, profiles) = app.get(&profiles_uri).await;

        assert_eq!(
            (&profiles[0]["id"], &profiles[0]["machine_model_id"]),
            (&p200_profile["id"], &a100["id"]),
            "the profile moves to the replacement"
        );
    }
}
