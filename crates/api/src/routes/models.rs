//! The printer models machines are bought as.

use acebau_database::{
    Database, Record, Validated,
    models::{MachineOwner, Model, ModelId, ModelPatch},
};
use axum::{extract::State, http::StatusCode};

use crate::{
    json::Json,
    path::Path,
    response::ErrorResponse,
    routes::{crud, machines::ConfirmedMachines},
};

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
pub async fn list_models(database: State<Database>) -> Result<Json<Vec<ModelRecord>>, ErrorResponse> {
    crud::list::<Model>(database).await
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
    database: State<Database>,
    entity: Json<Validated<Model>>,
) -> Result<(StatusCode, Json<ModelRecord>), ErrorResponse> {
    crud::create::<Model>(database, entity).await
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
pub async fn get_model(database: State<Database>, id: Path<ModelId>) -> Result<Json<ModelRecord>, ErrorResponse> {
    crud::get::<Model>(database, id).await
}

/// Changes the fields the body holds and keeps the others. An empty body changes nothing and answers the
/// model as it is.
#[utoipa::path(
    patch,
    path = "/api/models/{id}",
    tag = "models",
    params(("id" = i64, Path, description = "The model's identifier")),
    request_body = ModelPatch,
    responses(
        (status = OK, description = "The model as saved", body = ModelRecord),
        (status = NOT_FOUND, description = "No model has this identifier", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "The body is malformed or a value breaks a rule", body = ErrorResponse),
        (status = CONFLICT, description = "Another model has this brand and name", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn update_model(
    database: State<Database>,
    id: Path<ModelId>,
    patch: Json<ModelPatch>,
) -> Result<Json<ModelRecord>, ErrorResponse> {
    crud::update::<Model>(database, id, patch).await
}

/// Deletes a model for good, with its machines.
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
    database
        .delete_with_machines(MachineOwner::Model(id), &confirmed.machines)
        .await?;

    Ok(StatusCode::NO_CONTENT)
}

#[cfg(test)]
mod tests {
    use axum::http::StatusCode;
    use serde_json::{Value, json};
    use sqlx::PgPool;

    use crate::test::TestApp;

    /// A valid model body of `brand` named `name`, without its optional maintenance.
    fn model(brand: &str, name: &str) -> Value {
        json!({
            "brand": brand,
            "name": name,
            "power": "200",
            "lifetime": "21900",
        })
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn models_are_created_listed_read_updated_and_deleted(pool: PgPool) {
        let app = TestApp::new(pool);
        let h2d = model(" Bambu Lab ", " H2D ");

        let (status, created) = app.json("POST", "/api/models", &h2d).await;

        assert_eq!(status, StatusCode::CREATED);
        assert_eq!(created["brand"], "Bambu Lab");
        assert_eq!(created["name"], "H2D");
        assert_eq!(created["power"], "200");
        assert_eq!(created["lifetime"], "21900");
        assert_eq!(created["maintenance"], Value::Null);

        for body in [model("Prusa", "MK3S+"), model("Bambu Lab", "P1S")] {
            let (status, _) = app.json("POST", "/api/models", &body).await;

            assert_eq!(status, StatusCode::CREATED);
        }

        let (status, list) = app.get("/api/models").await;
        let names: Vec<_> = list
            .as_array()
            .unwrap()
            .iter()
            .map(|item| json!([item["brand"], item["name"]]))
            .collect();

        assert_eq!(status, StatusCode::OK);
        assert_eq!(
            names,
            [
                json!(["Bambu Lab", "H2D"]),
                json!(["Bambu Lab", "P1S"]),
                json!(["Prusa", "MK3S+"])
            ]
        );

        let uri = format!("/api/models/{}", created["id"]);
        let (status, updated) = app.json("PATCH", &uri, &json!({ "maintenance": "165.50" })).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(updated["maintenance"], "165.50");
        assert_eq!(updated["power"], "200", "fields left out keep their value");
        assert_eq!(updated["name"], "H2D");

        let (status, unchanged) = app.json("PATCH", &uri, &json!({})).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(unchanged, updated, "an absent field changes nothing");

        let (status, cleared) = app.json("PATCH", &uri, &json!({ "maintenance": null })).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(cleared["maintenance"], Value::Null);

        let (status, read) = app.get(&uri).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(read, cleared);

        let (status, body) = app.json("DELETE", &uri, &json!({ "machines": [] })).await;

        assert_eq!(status, StatusCode::NO_CONTENT);
        assert_eq!(body, Value::Null);

        let (status, body) = app.get(&uri).await;

        assert_eq!(status, StatusCode::NOT_FOUND);
        assert_eq!(body["code"], "not_found");
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn invalid_models_are_rejected_as_invalid_input(pool: PgPool) {
        let app = TestApp::new(pool);
        let invalid_values = [
            ("brand", json!(" ")),
            ("brand", json!("Bambu\u{0}Lab")),
            ("name", json!("")),
            ("name", json!(null)),
            ("power", json!("0")),
            ("power", json!(200)),
            ("lifetime", json!("-1")),
            ("lifetime", json!("1.00000000000000000000000000001")),
            ("maintenance", json!("-0.01")),
        ];

        for (field, value) in &invalid_values {
            let mut body = model("Bambu Lab", "H2D");

            body[field] = value.clone();
            let (status, error) = app.json("POST", "/api/models", &body).await;

            assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
            assert_eq!(error["code"], "invalid_input", "{body}");
        }

        let (_, list) = app.get("/api/models").await;

        assert_eq!(list, json!([]));

        let h2d = model("Bambu Lab", "H2D");
        let (_, created) = app.json("POST", "/api/models", &h2d).await;
        let uri = format!("/api/models/{}", created["id"]);

        for (field, value) in invalid_values {
            let patch = json!({ field: value });
            let (status, error) = app.json("PATCH", &uri, &patch).await;

            assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{patch}");
            assert_eq!(error["code"], "invalid_input", "{patch}");
        }

        let (_, read) = app.get(&uri).await;

        assert_eq!(read, created, "a rejected patch changes nothing");
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn model_brands_and_names_are_unique_together(pool: PgPool) {
        let app = TestApp::new(pool);
        let h2d = model("Bambu Lab", "H2D");
        let creality = model("Creality", "H2D");
        let (_, created) = app.json("POST", "/api/models", &h2d).await;
        let (status, other) = app.json("POST", "/api/models", &creality).await;

        assert_eq!(status, StatusCode::CREATED, "another brand may use the same name");

        let spaced_h2d = model(" Bambu Lab ", " H2D ");
        let (status, error) = app.json("POST", "/api/models", &spaced_h2d).await;

        assert_eq!(status, StatusCode::CONFLICT);
        assert_eq!(error["code"], "name_taken");

        let rebrand = json!({ "brand": "Bambu Lab" });
        let uri = format!("/api/models/{}", other["id"]);
        let (status, error) = app.json("PATCH", &uri, &rebrand).await;

        assert_eq!(status, StatusCode::CONFLICT);
        assert_eq!(error["code"], "name_taken");

        let uri = format!("/api/models/{}", created["id"]);
        let (status, _) = app.json("PATCH", &uri, &rebrand).await;

        assert_eq!(status, StatusCode::OK, "a model keeps its own brand and name");
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn unknown_models_are_not_found(pool: PgPool) {
        let app = TestApp::new(pool);

        for uri in ["/api/models/1", "/api/models/unknown"] {
            let (get_status, get_error) = app.get(uri).await;
            let (patch_status, patch_error) = app.json("PATCH", uri, &json!({})).await;
            let (delete_status, delete_error) = app.json("DELETE", uri, &json!({ "machines": [] })).await;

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
