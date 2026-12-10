//! The materials that go into products.

use acebau_database::{
    Database, Page, PageQuery, Record, Validated,
    models::{Material, MaterialId, MaterialPatch},
};
use axum::{extract::State, http::StatusCode};

use crate::{json::Json, path::Path, query::Query, response::ErrorResponse, routes::crud};

type MaterialRecord = Record<Material>;
type MaterialPage = Page<Material>;

/// Lists every material, or a page of them with how many there are, ordered by name.
#[utoipa::path(
    get,
    path = "/api/materials",
    tag = "materials",
    params(PageQuery),
    responses(
        (status = OK, description = "The materials or a page of them, ordered by name, with how many there are", body = MaterialPage),
        (status = UNPROCESSABLE_ENTITY, description = "A query parameter is malformed, or an offset comes without a limit", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn list_materials(
    database: State<Database>,
    query: Query<PageQuery>,
) -> Result<Json<MaterialPage>, ErrorResponse> {
    crud::list::<Material>(database, query).await
}

/// Creates a material. Its category is an existing material category, or a new one added to the list with it.
#[utoipa::path(
    post,
    path = "/api/materials",
    tag = "materials",
    request_body = Material,
    responses(
        (status = CREATED, description = "The created material", body = MaterialRecord),
        (status = UNPROCESSABLE_ENTITY, description = "The body is malformed, a value breaks a rule, such as an unknown unit or kind, the category is a value of another list (`invalid_input`), or it does not exist (`unknown_reference`)", body = ErrorResponse),
        (status = CONFLICT, description = "Another material has this name, or the material categories list already has the new category", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn create_material(
    database: State<Database>,
    entity: Json<Validated<Material>>,
) -> Result<(StatusCode, Json<MaterialRecord>), ErrorResponse> {
    crud::create::<Material>(database, entity).await
}

/// Reads a material.
#[utoipa::path(
    get,
    path = "/api/materials/{id}",
    tag = "materials",
    params(("id" = MaterialId, Path, description = "The material's identifier")),
    responses(
        (status = OK, description = "The material", body = MaterialRecord),
        (status = NOT_FOUND, description = "No material has this identifier", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn get_material(
    database: State<Database>,
    id: Path<MaterialId>,
) -> Result<Json<MaterialRecord>, ErrorResponse> {
    crud::get::<Material>(database, id).await
}

/// Changes the fields the body holds and keeps the others; `null` clears an optional field. A new category is added to
/// the material categories list with the change. An empty JSON object changes nothing and answers the material as it
/// is.
#[utoipa::path(
    patch,
    path = "/api/materials/{id}",
    tag = "materials",
    params(("id" = MaterialId, Path, description = "The material's identifier")),
    request_body = MaterialPatch,
    responses(
        (status = OK, description = "The material as saved", body = MaterialRecord),
        (status = NOT_FOUND, description = "No material has this identifier", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "The body is malformed, a value breaks a rule, such as an unknown unit or kind, the category is a value of another list (`invalid_input`), or it does not exist (`unknown_reference`)", body = ErrorResponse),
        (status = CONFLICT, description = "Another material has this name, or the material categories list already has the new category", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn update_material(
    database: State<Database>,
    id: Path<MaterialId>,
    patch: Json<MaterialPatch>,
) -> Result<Json<MaterialRecord>, ErrorResponse> {
    crud::update::<Material>(database, id, patch).await
}

/// Deletes a material for good.
#[utoipa::path(
    delete,
    path = "/api/materials/{id}",
    tag = "materials",
    params(("id" = MaterialId, Path, description = "The material's identifier")),
    responses(
        (status = NO_CONTENT, description = "The material is deleted"),
        (status = NOT_FOUND, description = "No material has this identifier", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn delete_material(database: State<Database>, id: Path<MaterialId>) -> Result<StatusCode, ErrorResponse> {
    crud::delete::<Material>(database, id).await
}

#[cfg(test)]
mod tests {
    use axum::http::StatusCode;
    use serde_json::{Value, json};
    use sqlx::PgPool;

    use crate::testing::TestApp;

    /// The material categories, each with its number of uses, in order.
    async fn material_categories(app: &TestApp) -> Vec<(Value, Value)> {
        let (status, list) = app.get("/api/list-values?kind=material_category").await;

        assert_eq!(status, StatusCode::OK, "{list}");

        list.as_array()
            .unwrap()
            .iter()
            .map(|value| (value["name"].clone(), value["uses"].clone()))
            .collect()
    }

    /// Creates `material`, checking it is created, and returns it.
    async fn create(app: &TestApp, material: Value) -> Value {
        let (status, created) = app.json("POST", "/api/materials", &material).await;

        assert_eq!(status, StatusCode::CREATED, "{created}");

        created
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn materials_are_created_listed_read_updated_and_deleted(pool: PgPool) {
        let app = TestApp::new(pool);
        let created = create(&app, json!({ "name": " Câble textile ", "unit": "metre" })).await;

        assert_eq!(created["name"], "Câble textile");
        assert_eq!(created["unit"], "metre");
        assert_eq!(created["category"], Value::Null);
        assert_eq!(created["kind"], "component", "a new material is a component");
        assert_eq!(created["note"], Value::Null);

        let carton = create(
            &app,
            json!({ "name": "Carton 30×20×20", "unit": "piece", "kind": "packaging" }),
        )
        .await;

        assert_eq!(carton["kind"], "packaging");

        let (status, list) = app.get("/api/materials").await;
        let names: Vec<_> = list["records"]
            .as_array()
            .unwrap()
            .iter()
            .map(|item| item["name"].clone())
            .collect();

        assert_eq!(status, StatusCode::OK);
        assert_eq!(names, ["Carton 30×20×20", "Câble textile"]);

        let uri = format!("/api/materials/{}", created["id"]);
        let changeset = json!({ "unit": "gram", "kind": "packaging", "note": "Coloris lin" });

        let (status, updated) = app.json("PATCH", &uri, &changeset).await;

        assert_eq!(status, StatusCode::OK, "{updated}");
        assert_eq!(updated["name"], "Câble textile", "fields left out keep their value");
        assert_eq!(updated["unit"], "gram");
        assert_eq!(updated["kind"], "packaging");
        assert_eq!(updated["note"], "Coloris lin");

        let (status, read) = app.get(&uri).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(read, updated);

        let (status, cleared) = app.json("PATCH", &uri, &json!({ "note": null })).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(cleared["note"], Value::Null);

        let (status, body) = app.delete(&uri).await;

        assert_eq!(status, StatusCode::NO_CONTENT);
        assert_eq!(body, Value::Null);

        for (status, error) in [
            app.get(&uri).await,
            app.json("PATCH", &uri, &json!({})).await,
            app.delete(&uri).await,
        ] {
            assert_eq!(status, StatusCode::NOT_FOUND);
            assert_eq!(error["code"], "not_found");
        }
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn materials_pick_or_add_their_category_and_follow_its_renames_and_deletion(pool: PgPool) {
        let app = TestApp::new(pool);
        let cable = create(
            &app,
            json!({ "name": "Câble textile", "unit": "metre", "category": { "new": "Électrique" } }),
        )
        .await;
        let electrique = cable["category"].clone();

        assert!(
            electrique["id"].is_i64(),
            "a new category is read back as an existing one: {electrique}"
        );

        let socket = create(
            &app,
            json!({ "name": "Douille E14", "unit": "piece", "category": electrique }),
        )
        .await;

        assert_eq!(socket["category"], electrique);
        assert_eq!(material_categories(&app).await, [(json!("Électrique"), json!(2))]);

        let electrique_uri = format!("/api/list-values/{}", electrique["id"]);
        let (status, uses) = app.get(&format!("{electrique_uri}/uses")).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(
            uses,
            json!([
                { "item": "material", "item_id": cable["id"], "name": "Câble textile" },
                { "item": "material", "item_id": socket["id"], "name": "Douille E14" },
            ])
        );

        let (status, renamed) = app
            .json("PATCH", &electrique_uri, &json!({ "name": "Électricité" }))
            .await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(renamed["uses"], 2, "a rename keeps the uses");

        let cable_uri = format!("/api/materials/{}", cable["id"]);
        let (status, noted) = app.json("PATCH", &cable_uri, &json!({ "note": "Coloris lin" })).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(
            noted["category"], electrique,
            "a change leaving the category out keeps it"
        );

        let (status, moved) = app
            .json("PATCH", &cable_uri, &json!({ "category": { "new": "Textile" } }))
            .await;

        assert_eq!(status, StatusCode::OK);
        assert_ne!(moved["category"], electrique);
        assert_eq!(
            material_categories(&app).await,
            [(json!("Textile"), json!(1)), (json!("Électricité"), json!(1))]
        );

        let (status, _) = app.delete(&electrique_uri).await;

        assert_eq!(status, StatusCode::NO_CONTENT);

        let (_, socket) = app.get(&format!("/api/materials/{}", socket["id"])).await;

        assert_eq!(socket["category"], Value::Null, "deleting a category empties it");

        let (status, cleared) = app.json("PATCH", &cable_uri, &json!({ "category": null })).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(cleared["category"], Value::Null);
        assert_eq!(material_categories(&app).await, [(json!("Textile"), json!(0))]);
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn a_category_must_be_a_material_category_and_a_new_one_must_be_new(pool: PgPool) {
        let app = TestApp::new(pool);
        let (_, collection) = app
            .json(
                "POST",
                "/api/list-values",
                &json!({ "kind": "collection", "name": "Lumen" }),
            )
            .await;
        let (_, bois) = app
            .json(
                "POST",
                "/api/list-values",
                &json!({ "kind": "material_category", "name": "Bois" }),
            )
            .await;

        let other_list = json!({ "name": "Douille E14", "unit": "piece", "category": { "id": collection["id"] } });
        let (status, error) = app.json("POST", "/api/materials", &other_list).await;

        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(error["code"], "invalid_input");

        let unknown = json!({ "name": "Douille E14", "unit": "piece", "category": { "id": 999_999 } });
        let (status, error) = app.json("POST", "/api/materials", &unknown).await;

        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(error["code"], "unknown_reference");

        let taken = json!({ "name": "Douille E14", "unit": "piece", "category": { "new": "Bois" } });
        let (status, error) = app.json("POST", "/api/materials", &taken).await;

        assert_eq!(status, StatusCode::CONFLICT);
        assert_eq!(error["code"], "name_taken");

        let (status, list) = app.get("/api/materials").await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(list["total"], 0, "a refused material is not stored");

        let socket = create(
            &app,
            json!({ "name": "Douille E14", "unit": "piece", "category": { "id": bois["id"] } }),
        )
        .await;
        let uri = format!("/api/materials/{}", socket["id"]);
        let (status, error) = app
            .json("PATCH", &uri, &json!({ "category": { "id": collection["id"] } }))
            .await;

        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(error["code"], "invalid_input");
        assert_eq!(material_categories(&app).await, [(json!("Bois"), json!(1))]);
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn materials_are_read_page_by_page_ordered_by_name(pool: PgPool) {
        let app = TestApp::new(pool);

        for name in ["Douille E14", "Câble textile", "Domino Wago"] {
            create(&app, json!({ "name": name, "unit": "piece" })).await;
        }

        let (status, first) = app.get("/api/materials?limit=2").await;
        let (_, last) = app.get("/api/materials?limit=2&offset=2").await;
        let names = |page: &Value| {
            page["records"]
                .as_array()
                .unwrap()
                .iter()
                .map(|record| record["name"].clone())
                .collect::<Vec<_>>()
        };

        assert_eq!(status, StatusCode::OK);
        assert_eq!(names(&first), ["Câble textile", "Domino Wago"]);
        assert_eq!((&first["total"], &first["next"]), (&json!(3), &json!(2)));
        assert_eq!(names(&last), ["Douille E14"]);
        assert_eq!(last.get("next"), None, "the last page has no next offset");
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn invalid_materials_are_rejected(pool: PgPool) {
        let app = TestApp::new(pool);

        for body in [
            json!({ "name": "Douille E14" }),
            json!({ "name": " ", "unit": "piece" }),
            json!({ "name": "Douille E14", "unit": "litre" }),
            json!({ "name": "Douille E14", "unit": "piece", "kind": "tool" }),
            json!({ "name": "Douille E14", "unit": "piece", "kind": null }),
            json!({ "name": "Douille E14", "unit": "piece", "category": "Électrique" }),
            json!({ "name": "Douille E14", "unit": "piece", "category": { "new": " " } }),
            json!({ "name": "Douille E14", "unit": "piece", "category": { "name": "Électrique" } }),
            json!({ "name": "Douille E14", "unit": "piece", "category": { "id": 1, "new": "Bois" } }),
            json!({ "name": "Douille E14", "unit": "piece", "note": "" }),
        ] {
            let (status, error) = app.json("POST", "/api/materials", &body).await;

            assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
            assert_eq!(error["code"], "invalid_input", "{body}");
        }

        let socket = json!({ "name": "Douille E14", "unit": "piece" });
        let created = create(&app, socket.clone()).await;
        let (status, error) = app.json("POST", "/api/materials", &socket).await;

        assert_eq!(status, StatusCode::CONFLICT);
        assert_eq!(error["code"], "name_taken");

        let uri = format!("/api/materials/{}", created["id"]);

        for patch in [
            json!({ "unit": null }),
            json!({ "kind": "tool" }),
            json!({ "name": " " }),
        ] {
            let (status, error) = app.json("PATCH", &uri, &patch).await;

            assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{patch}");
            assert_eq!(error["code"], "invalid_input", "{patch}");
        }
    }
}
