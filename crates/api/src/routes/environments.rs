//! The environments machines run in.

use acebau_database::{
    Connection, Database, DeletionImpact, Page, PageQuery, Record, Validated,
    models::{Environment, EnvironmentId, EnvironmentPatch},
};
use axum::{extract::State, http::StatusCode};

use crate::{files::Files, json::Json, path::Path, query::Query, response::ErrorResponse, routes::crud};

type EnvironmentRecord = Record<Environment>;
type EnvironmentPage = Page<Record<Environment>>;

/// Lists every environment, or a page of them with how many there are, ordered by name.
#[utoipa::path(
    get,
    path = "/api/environments",
    tag = "environments",
    params(PageQuery),
    responses(
        (status = OK, description = "The environments or a page of them, ordered by name, with how many there are", body = EnvironmentPage),
        (status = UNPROCESSABLE_ENTITY, description = "A query parameter is malformed, or an offset comes without a limit", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn list_environments(
    database: State<Database>,
    query: Query<PageQuery>,
) -> Result<Json<EnvironmentPage>, ErrorResponse> {
    crud::list::<Environment>(database, query).await
}

/// Creates an environment.
#[utoipa::path(
    post,
    path = "/api/environments",
    tag = "environments",
    request_body = Environment,
    responses(
        (status = CREATED, description = "The created environment", body = EnvironmentRecord),
        (status = UNPROCESSABLE_ENTITY, description = "The body is malformed or a value breaks a rule", body = ErrorResponse),
        (status = CONFLICT, description = "Another environment has this name", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn create_environment(
    database: State<Database>,
    entity: Json<Validated<Environment>>,
) -> Result<(StatusCode, Json<EnvironmentRecord>), ErrorResponse> {
    crud::create::<Environment>(database, entity).await
}

/// Reads an environment.
#[utoipa::path(
    get,
    path = "/api/environments/{environment_id}",
    tag = "environments",
    params(("environment_id" = EnvironmentId, Path, description = "The environment's identifier")),
    responses(
        (status = OK, description = "The environment", body = EnvironmentRecord),
        (status = NOT_FOUND, description = "No environment has this identifier", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn get_environment(
    database: State<Database>,
    environment_id: Path<EnvironmentId>,
) -> Result<Json<EnvironmentRecord>, ErrorResponse> {
    crud::get::<Environment>(database, environment_id).await
}

/// Changes the fields the body holds and keeps the others. An empty JSON object changes nothing and answers the
/// environment as it is.
#[utoipa::path(
    patch,
    path = "/api/environments/{environment_id}",
    tag = "environments",
    params(("environment_id" = EnvironmentId, Path, description = "The environment's identifier")),
    request_body = EnvironmentPatch,
    responses(
        (status = OK, description = "The environment as saved", body = EnvironmentRecord),
        (status = NOT_FOUND, description = "No environment has this identifier", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "The body is malformed or a value breaks a rule", body = ErrorResponse),
        (status = CONFLICT, description = "Another environment has this name", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn update_environment(
    database: State<Database>,
    environment_id: Path<EnvironmentId>,
    patch: Json<EnvironmentPatch>,
) -> Result<Json<EnvironmentRecord>, ErrorResponse> {
    crud::update::<Environment>(database, environment_id, patch).await
}

/// Lists what deleting an environment deletes with it: its machines and the product versions made there, each naming
/// `environment_id`, which a replacement given to the deletion takes instead. A version takes its variants along, and
/// its product when every version of the product is made there. Without a replacement, the deletion is refused while a
/// listed version is the current version of a product with versions made elsewhere.
#[utoipa::path(
    get,
    path = "/api/environments/{environment_id}/deletion-impact",
    tag = "environments",
    params(("environment_id" = EnvironmentId, Path, description = "The environment's identifier")),
    responses(
        (status = OK, description = "What deleting the environment deletes with it, by kind then label", body = Vec<DeletionImpact>),
        (status = NOT_FOUND, description = "No environment has this identifier", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn get_environment_deletion_impact(
    database: State<Database>,
    environment_id: Path<EnvironmentId>,
) -> Result<Json<Vec<DeletionImpact>>, ErrorResponse> {
    crud::deletion_impact::<Environment>(database, environment_id).await
}

/// Deletes an environment for good, with its machines and the product versions made there, as deleting each version
/// does, unless a replacement takes them. Without a replacement, a version made there that is the current version of a
/// product with versions made elsewhere needs another version of the product made current first.
#[utoipa::path(
    delete,
    path = "/api/environments/{environment_id}",
    tag = "environments",
    params(
        ("environment_id" = EnvironmentId, Path, description = "The environment's identifier"),
        ("replacement_id" = Option<EnvironmentId>, Query, description = "Another environment, which the deleted environment's machines and product versions take instead"),
    ),
    responses(
        (status = NO_CONTENT, description = "The environment is deleted, its machines and the product versions made there moved to the replacement or deleted"),
        (status = NOT_FOUND, description = "No environment has this identifier", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "The query is malformed, the replacement is not another environment (`unknown_reference`), or, without a replacement, the listed versions made there are the current versions of products with versions made elsewhere (`replacement_required`); nothing changes", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn delete_environment(
    State(mut database): State<Database>,
    State(files): State<Files>,
    Path(environment_id): Path<EnvironmentId>,
    Query(query): Query<crud::Replacement<EnvironmentId>>,
) -> Result<StatusCode, ErrorResponse> {
    if let Some(replacement_id) = query.replacement_id {
        database
            .repository::<Environment>()
            .replace(environment_id, replacement_id)
            .await?;

        return Ok(StatusCode::NO_CONTENT);
    }

    let removed_file_keys = database
        .repository::<Environment>()
        .delete_with_removed_file_keys(environment_id)
        .await?;

    files.discard_unkept(&removed_file_keys).await;

    Ok(StatusCode::NO_CONTENT)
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

    /// A valid environment body named `name`, without its optional fixed costs.
    fn environment(name: &str) -> Value {
        json!({
            "name": name,
            "electricity_price": "0.2016",
            "usage": "0.35",
            "labour_rate": "20",
        })
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn environments_are_created_listed_read_updated_and_deleted(pool: PgPool) {
        let app = TestApp::new(pool);
        let lorient = environment(" Local Lorient ");

        let (status, created) = app.json("POST", "/api/environments", &lorient).await;

        assert_eq!(status, StatusCode::CREATED);
        assert_eq!(created["name"], "Local Lorient");
        assert_eq!(created["electricity_price"], "0.2016");
        assert_eq!(created["usage"], "0.35");
        assert_eq!(created["fixed_costs"], Value::Null);
        assert_eq!(created["labour_rate"], "20");

        let atelier = environment("Atelier maison");
        let (status, _) = app.json("POST", "/api/environments", &atelier).await;

        assert_eq!(status, StatusCode::CREATED);

        let (status, list) = app.get("/api/environments").await;
        let names: Vec<_> = list["records"]
            .as_array()
            .unwrap()
            .iter()
            .map(|item| item["name"].clone())
            .collect();

        assert_eq!(status, StatusCode::OK);
        assert_eq!(names, ["Atelier maison", "Local Lorient"]);
        assert_eq!(list["total"], 2);
        assert_eq!(list.get("next"), None, "every environment is the last page");

        let uri = format!("/api/environments/{}", created["id"]);
        let changeset = json!({ "fixed_costs": "5400", "labour_rate": "22.50" });

        let (status, updated) = app.json("PATCH", &uri, &changeset).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(updated["fixed_costs"], "5400");
        assert_eq!(updated["labour_rate"], "22.50");
        assert_eq!(updated["name"], "Local Lorient", "fields left out keep their value");
        assert_eq!(updated["electricity_price"], "0.2016");

        let (status, unchanged) = app.json("PATCH", &uri, &json!({})).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(unchanged, updated, "an absent field changes nothing");

        let (status, cleared) = app.json("PATCH", &uri, &json!({ "fixed_costs": null })).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(cleared["fixed_costs"], Value::Null);
        assert_eq!(cleared["labour_rate"], "22.50");

        let rejected = json!({ "name": "Renamed", "labour_rate": null });
        let (status, error) = app.json("PATCH", &uri, &rejected).await;

        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(error["code"], "invalid_input");

        let (status, read) = app.get(&uri).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(read, cleared, "a rejected patch changes no field");

        let (status, body) = app.delete(&uri).await;

        assert_eq!(status, StatusCode::NO_CONTENT);
        assert_eq!(body, Value::Null);

        let (status, body) = app.get(&uri).await;

        assert_eq!(status, StatusCode::NOT_FOUND);
        assert_eq!(body["code"], "not_found");
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn fixed_costs_round_trip_zero_and_null(pool: PgPool) {
        let app = TestApp::new(pool);

        for (fixed_costs, expected, changed, changed_expected) in [
            (json!("0"), json!("0"), Value::Null, Value::Null),
            (Value::Null, Value::Null, json!("0"), json!("0")),
        ] {
            let mut input = environment(&format!("Environment {fixed_costs}"));

            input["fixed_costs"] = fixed_costs;
            let (_, created) = app.json("POST", "/api/environments", &input).await;

            assert_eq!(created["fixed_costs"], expected);

            let uri = format!("/api/environments/{}", created["id"]);

            for patch in [
                json!({}),
                json!({ "fixed_costs": expected.clone() }),
                json!({ "fixed_costs": changed.clone() }),
            ] {
                let (_, written) = app.json("PATCH", &uri, &patch).await;
                let (_, read) = app.get(&uri).await;
                let wanted =
                    if patch.as_object().unwrap().contains_key("fixed_costs") && patch["fixed_costs"] == changed {
                        changed_expected.clone()
                    } else {
                        expected.clone()
                    };

                assert_eq!(written["fixed_costs"], wanted);
                assert_eq!(read["fixed_costs"], wanted);
            }
        }
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn a_patch_preserves_a_stored_name_byte_for_byte(pool: PgPool) {
        let ids: Vec<i64> = sqlx::query_scalar(
            "INSERT INTO environments (name, electricity_price, usage, labour_rate) \
             VALUES ($1, 0.2, 0.5, 20), ('Local Lorient', 0.2, 0.5, 20) RETURNING id",
        )
        .bind("\u{00a0}Local Lorient")
        .fetch_all(&pool)
        .await
        .unwrap();
        let app = TestApp::new(pool.clone());
        let id = ids.first().copied().unwrap();
        let uri = format!("/api/environments/{id}");
        let (status, updated) = app.json("PATCH", &uri, &json!({ "labour_rate": "25" })).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(updated["name"], "\u{00a0}Local Lorient");
        assert_eq!(updated["labour_rate"], "25");

        let stored: String = sqlx::query_scalar("SELECT name FROM environments WHERE id = $1")
            .bind(id)
            .fetch_one(&pool)
            .await
            .unwrap();

        assert_eq!(stored, "\u{00a0}Local Lorient");
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn a_stored_blank_name_is_rejected_without_normalizing_it(pool: PgPool) {
        let id: i64 = sqlx::query_scalar(
            "INSERT INTO environments (name, electricity_price, usage, labour_rate) \
             VALUES ($1, 0.2, 0.5, 20) RETURNING id",
        )
        .bind("\u{00a0} \t")
        .fetch_one(&pool)
        .await
        .unwrap();
        let app = TestApp::new(pool);
        let uri = format!("/api/environments/{id}");

        for (status, error) in [
            app.get(&uri).await,
            app.json("PATCH", &uri, &json!({ "labour_rate": "25" })).await,
        ] {
            assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
            assert_eq!(error["code"], "unavailable");
        }
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn invalid_environments_are_rejected_as_invalid_input(pool: PgPool) {
        let app = TestApp::new(pool);
        let invalid_values = [
            ("name", json!("  ")),
            ("name", json!("Local\u{0}Lorient")),
            ("electricity_price", json!("-0.01")),
            ("electricity_price", json!(0.18)),
            ("electricity_price", json!("cheap")),
            ("usage", json!("0")),
            ("usage", json!("1.01")),
            ("usage", json!("1.00000000000000000000000000001")),
            ("fixed_costs", json!("-1")),
        ];
        let mut invalid = Vec::new();

        for (field, value) in invalid_values.iter().cloned().chain([("labour_rate", json!(null))]) {
            let mut body = environment("Local Lorient");

            body[field] = value;
            invalid.push(body);
        }

        for body in &invalid {
            let (status, error) = app.json("POST", "/api/environments", body).await;

            assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
            assert_eq!(error["code"], "invalid_input", "{body}");
        }

        let request = Request::post("/api/environments")
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from("{"))
            .unwrap();
        let (status, _, error) = app.send(request).await;

        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(error["code"], "invalid_input");

        let (_, list) = app.get("/api/environments").await;

        assert_eq!(list, json!({ "records": [], "total": 0 }));

        let atelier = environment("Atelier maison");
        let (_, created) = app.json("POST", "/api/environments", &atelier).await;
        let uri = format!("/api/environments/{}", created["id"]);

        for (field, value) in invalid_values {
            let changeset = json!({ field: value });
            let (status, error) = app.json("PATCH", &uri, &changeset).await;

            assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{changeset}");
            assert_eq!(error["code"], "invalid_input", "{changeset}");
        }

        let (_, read) = app.get(&uri).await;

        assert_eq!(read, created, "a rejected changeset changes nothing");
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn rejected_input_is_not_reflected_in_error_context(pool: PgPool) {
        let app = TestApp::new(pool);
        let mut invalid_body = environment("Local Lorient");
        let rejected_body = "do-not-echo-this-decimal";
        let rejected_path = "do-not-echo-this-identifier";

        invalid_body["electricity_price"] = json!(rejected_body);
        let (status, error) = app.json("POST", "/api/environments", &invalid_body).await;

        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(error["code"], "invalid_input");
        assert!(!error.to_string().contains(rejected_body));

        let (status, error) = app.get(&format!("/api/environments/{rejected_path}")).await;

        assert_eq!(status, StatusCode::NOT_FOUND);
        assert_eq!(error["code"], "not_found");
        assert!(!error.to_string().contains(rejected_path));
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn environment_names_are_unique(pool: PgPool) {
        let app = TestApp::new(pool);
        let lorient = environment("Local Lorient");
        let spaced_lorient = environment(" Local Lorient ");
        let atelier = environment("Atelier maison");
        let (_, created) = app.json("POST", "/api/environments", &lorient).await;
        let (_, other) = app.json("POST", "/api/environments", &atelier).await;
        let (status, error) = app.json("POST", "/api/environments", &spaced_lorient).await;

        assert_eq!(status, StatusCode::CONFLICT);
        assert_eq!(error["code"], "name_taken");

        let rename = json!({ "name": "Local Lorient" });
        let uri = format!("/api/environments/{}", other["id"]);
        let (status, error) = app.json("PATCH", &uri, &rename).await;

        assert_eq!(status, StatusCode::CONFLICT);
        assert_eq!(error["code"], "name_taken");

        let uri = format!("/api/environments/{}", created["id"]);
        let (status, _) = app.json("PATCH", &uri, &rename).await;

        assert_eq!(status, StatusCode::OK, "an environment keeps its own name");
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn unknown_environments_are_not_found(pool: PgPool) {
        let app = TestApp::new(pool);

        for uri in ["/api/environments/1", "/api/environments/unknown"] {
            let (get_status, get_error) = app.get(uri).await;
            let (impact_status, impact_error) = app.get(&format!("{uri}/deletion-impact")).await;
            let (patch_status, patch_error) = app.json("PATCH", uri, &json!({})).await;
            let (delete_status, delete_error) = app.delete(uri).await;

            for (status, error) in [
                (get_status, get_error),
                (impact_status, impact_error),
                (patch_status, patch_error),
                (delete_status, delete_error),
            ] {
                assert_eq!(status, StatusCode::NOT_FOUND, "{uri}");
                assert_eq!(error["code"], "not_found", "{uri}");
            }
        }
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn environments_are_read_page_by_page_each_once(pool: PgPool) {
        // Named in the reverse order of their identifiers, so reading them by name tells the two orders apart.
        let mut ids: Vec<i64> = sqlx::query_scalar(
            "INSERT INTO environments (name, electricity_price, usage, labour_rate) \
             SELECT 'Environment ' || lpad(n::text, 2, '0'), 0.2, 0.5, 20 FROM generate_series(40, 1, -1) AS n \
             RETURNING id",
        )
        .fetch_all(&pool)
        .await
        .unwrap();

        ids.reverse();

        let app = TestApp::new(pool);
        let mut read = Vec::new();
        let mut sizes = Vec::new();
        let mut offset = 0;

        for expected_next in [Some(15), Some(30), None] {
            let uri = format!("/api/environments?limit=15&offset={offset}");
            let (status, page) = app.get(&uri).await;
            let records = page["records"].as_array().unwrap();
            let next = page.get("next").map(|next| next.as_u64().unwrap());

            assert_eq!(status, StatusCode::OK, "{uri}");
            assert_eq!(page["total"], 40, "{uri}");
            assert_eq!(next, expected_next, "{uri}: the last page has no next offset");

            sizes.push(records.len());
            read.extend(records.iter().map(|record| record["id"].as_i64().unwrap()));
            offset = next.unwrap_or_default();
        }

        assert_eq!(sizes, [15, 15, 10]);
        assert_eq!(read, ids, "every environment is read once, ordered by name");

        let (status, first) = app.get("/api/environments?limit=15").await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(first["records"][0]["id"], ids[0], "the offset is 0 when left out");

        let (status, beyond) = app.get("/api/environments?limit=15&offset=40").await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(
            beyond,
            json!({ "records": [], "total": 40 }),
            "a page past the end still counts the list"
        );
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn invalid_page_parameters_are_rejected_as_invalid_input(pool: PgPool) {
        let app = TestApp::new(pool);

        for query in ["offset=15", "limit=0", "limit=ten", "limit=15&offset=-1"] {
            let (status, error) = app.get(&format!("/api/environments?{query}")).await;

            assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{query}");
            assert_eq!(error["code"], "invalid_input", "{query}");
        }
    }

    /// Creates the record `body` at `uri`, checking it is created, and returns it.
    async fn create(app: &TestApp, uri: &str, body: &Value) -> Value {
        let (status, created) = app.json("POST", uri, body).await;

        assert_eq!(status, StatusCode::CREATED, "{created}");

        created
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn deleting_an_environment_lists_then_deletes_its_machines_and_the_product_versions_made_there(pool: PgPool) {
        let app = TestApp::new(pool);
        let workshop = create(&app, "/api/environments", &environment("Atelier")).await;
        let annex = create(&app, "/api/environments", &environment("Annexe")).await;
        let uri = format!("/api/environments/{}", workshop["id"]);
        let model =
            json!({ "brand": "Bambu Lab", "name": "P1S", "power_consumption": "200", "average_lifetime": "78840000" });
        let model = create(&app, "/api/machine-models", &model).await;
        let mut machines = Vec::new();

        for nickname in ["Bambi", "Alpha"] {
            let machine = json!({
                "nickname": nickname,
                "machine_model_id": model["id"],
                "environment_id": workshop["id"],
                "purchase_price": "549",
                "nozzle_diameter": "400",
                "printed_time": "0",
            });

            machines.push(create(&app, "/api/machines", &machine).await);
        }

        let mut versions = Vec::new();

        for (name, environments) in [("Desk", vec![&workshop]), ("Floor", vec![&annex, &workshop])] {
            let product = json!({ "category": { "name": "Lamp" }, "collection": { "name": "Ondra" }, "name": name });
            let product = create(&app, "/api/products", &product).await;
            let versions_uri = format!("/api/products/{}/versions", product["id"]);

            for environment in environments {
                let new = json!({ "price": "120", "labour_time": "1800", "environment_id": environment["id"] });

                versions.push((product.clone(), create(&app, &versions_uri, &new).await));
            }
        }

        let desk_version_uri = format!("/api/products/{}/versions/{}", versions[0].0["id"], versions[0].1["id"]);
        let (status, photo) = app.upload("POST", "/api/files", "Desk.png", b"PNG").await;

        assert_eq!(status, StatusCode::CREATED, "{photo}");

        let size = create(&app, "/api/referentials", &json!({ "name": "Taille", "shape": "code" })).await;
        let entries_uri = format!("/api/referentials/{}/entries", size["id"]);
        let medium = create(&app, &entries_uri, &json!({ "name": "M" })).await;
        let large = create(&app, &entries_uri, &json!({ "name": "L" })).await;
        let option = json!({ "referential_id": size["id"], "value_ids": [medium["id"], large["id"]] });
        let option = create(&app, &format!("{desk_version_uri}/options"), &option).await;
        let mut variants = Vec::new();

        for (entry, photo_file_id) in [(&medium, Value::Null), (&large, photo["id"].clone())] {
            let new = json!({
                "values": [{ "option_id": option["id"], "value_id": entry["id"] }],
                "photo_file_id": photo_file_id,
            });

            variants.push(create(&app, &format!("{desk_version_uri}/variants"), &new).await);
        }

        let (status, impact) = app.get(&format!("{uri}/deletion-impact")).await;
        let desk_parents = json!([
            { "kind": "product", "id": versions[0].0["id"] },
            { "kind": "product_version", "id": versions[0].1["id"] },
        ]);

        assert_eq!(status, StatusCode::OK, "{impact}");
        assert_eq!(
            impact,
            json!([
                {
                    "kind": "machine",
                    "id": machines[1]["id"],
                    "label": "Alpha",
                    "parents": [],
                    "effect": "deleted",
                    "field": "environment_id",
                    "takes": [],
                },
                {
                    "kind": "machine",
                    "id": machines[0]["id"],
                    "label": "Bambi",
                    "parents": [],
                    "effect": "deleted",
                    "field": "environment_id",
                    "takes": [],
                },
                {
                    "kind": "product_version",
                    "id": versions[0].1["id"],
                    "label": "Lamp Ondra Desk v1",
                    "parents": [{ "kind": "product", "id": versions[0].0["id"] }],
                    "effect": "deleted",
                    "field": "environment_id",
                    "takes": [
                        { "kind": "product", "id": versions[0].0["id"], "label": "Lamp Ondra Desk", "parents": [] },
                        {
                            "kind": "product_variant",
                            "id": variants[1]["id"],
                            "label": "OND-LAM-DES-L",
                            "parents": desk_parents,
                        },
                        {
                            "kind": "product_variant",
                            "id": variants[0]["id"],
                            "label": "OND-LAM-DES-M",
                            "parents": desk_parents,
                        },
                    ],
                },
                {
                    "kind": "product_version",
                    "id": versions[2].1["id"],
                    "label": "Lamp Ondra Floor v2",
                    "parents": [{ "kind": "product", "id": versions[2].0["id"] }],
                    "effect": "deleted",
                    "field": "environment_id",
                    "takes": [],
                },
            ])
        );

        let floor_uri = format!("/api/products/{}", versions[1].0["id"]);
        let (status, error) = app.delete(&uri).await;

        assert_eq!(
            (status, &error["code"], &error["items"]),
            (
                StatusCode::UNPROCESSABLE_ENTITY,
                &json!("replacement_required"),
                &json!([{
                    "kind": "product_version",
                    "id": versions[2].1["id"],
                    "label": "Lamp Ondra Floor v2",
                    "parents": [{ "kind": "product", "id": versions[2].0["id"] }],
                }])
            ),
            "a current version with versions made elsewhere needs another current version first"
        );
        assert_eq!(
            app.get(&format!("{uri}/deletion-impact")).await,
            (StatusCode::OK, impact),
            "a refused deletion changes nothing"
        );
        assert_eq!(
            app.json(
                "PATCH",
                &floor_uri,
                &json!({ "current_version_id": versions[1].1["id"] })
            )
            .await
            .0,
            StatusCode::OK
        );

        let (status, body) = app.delete(&uri).await;

        assert_eq!(status, StatusCode::NO_CONTENT, "{body}");

        for gone in [
            uri,
            format!("/api/machines/{}", machines[0]["id"]),
            format!("/api/machines/{}", machines[1]["id"]),
            format!("/api/products/{}", versions[0].0["id"]),
            desk_version_uri.clone(),
            format!("{desk_version_uri}/variants/{}", variants[0]["id"]),
            format!("{desk_version_uri}/variants/{}", variants[1]["id"]),
            format!("/api/products/{}/versions/{}", versions[2].0["id"], versions[2].1["id"]),
            format!("/api/files/{}", photo["id"]),
        ] {
            assert_eq!(app.get(&gone).await.0, StatusCode::NOT_FOUND, "{gone}");
        }

        assert_eq!(std::fs::read_dir(app.storage_dir()).unwrap().count(), 0);

        let (status, floor) = app.get(&floor_uri).await;

        assert_eq!(status, StatusCode::OK, "a product keeps its versions made elsewhere");
        assert_eq!(floor["current_version_id"], versions[1].1["id"]);
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn an_environment_without_machines_or_versions_touches_nothing(pool: PgPool) {
        let app = TestApp::new(pool);
        let created = create(&app, "/api/environments", &environment("Atelier")).await;
        let uri = format!("/api/environments/{}", created["id"]);

        assert_eq!(
            app.get(&format!("{uri}/deletion-impact")).await,
            (StatusCode::OK, json!([]))
        );
        assert_eq!(app.delete(&uri).await.0, StatusCode::NO_CONTENT);
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn a_replacement_takes_the_machines_and_product_versions_of_a_deleted_environment(pool: PgPool) {
        let app = TestApp::new(pool);
        let (_, [product, version, _]) = app.create_variant("Desk").await;
        let environment_id = &version["environment_id"];
        let uri = format!("/api/environments/{environment_id}");
        let annex = create(&app, "/api/environments", &environment("Annexe")).await;
        let model =
            json!({ "brand": "Bambu Lab", "name": "P1S", "power_consumption": "200", "average_lifetime": "78840000" });
        let model = create(&app, "/api/machine-models", &model).await;
        let machine = json!({
            "nickname": "Bambi",
            "machine_model_id": model["id"],
            "environment_id": environment_id,
            "purchase_price": "549",
            "nozzle_diameter": "400",
            "printed_time": "0",
        });
        let machine = create(&app, "/api/machines", &machine).await;

        for replacement_id in [environment_id.clone(), json!(999)] {
            let (status, error) = app.delete(&format!("{uri}?replacement_id={replacement_id}")).await;

            assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{error}");
            assert_eq!(error["code"], "unknown_reference");
        }

        let (status, body) = app.delete(&format!("{uri}?replacement_id={}", annex["id"])).await;

        assert_eq!(status, StatusCode::NO_CONTENT, "{body}");
        assert_eq!(app.get(&uri).await.0, StatusCode::NOT_FOUND);

        let (_, machine) = app.get(&format!("/api/machines/{}", machine["id"])).await;
        let (_, version) = app
            .get(&format!("/api/products/{}/versions/{}", product["id"], version["id"]))
            .await;

        assert_eq!(
            (&machine["environment_id"], &version["environment_id"]),
            (&annex["id"], &annex["id"]),
            "the machine and the version move to the replacement"
        );
    }
}
