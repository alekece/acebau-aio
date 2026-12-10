//! The environments machines run in.

use acebau_database::{
    Database, Page, Record, Validated,
    models::{Environment, EnvironmentId, EnvironmentPatch},
};
use axum::{extract::State, http::StatusCode};

use crate::{
    json::Json,
    path::Path,
    query::{PageQuery, Query},
    response::ErrorResponse,
    routes::crud,
};

type EnvironmentRecord = Record<Environment>;
type EnvironmentPage = Page<Environment>;

/// Lists the environments a page at a time, in identifier order, or every one ordered by name without a limit.
#[utoipa::path(
    get,
    path = "/api/environments",
    tag = "environments",
    params(PageQuery<EnvironmentId>),
    responses(
        (status = OK, description = "A page of environments, or every environment ordered by name", body = EnvironmentPage),
        (status = UNPROCESSABLE_ENTITY, description = "A query parameter is malformed, or a cursor comes without a limit", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn list_environments(
    database: State<Database>,
    query: Query<PageQuery<EnvironmentId>>,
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
    path = "/api/environments/{id}",
    tag = "environments",
    params(("id" = EnvironmentId, Path, description = "The environment's identifier")),
    responses(
        (status = OK, description = "The environment", body = EnvironmentRecord),
        (status = NOT_FOUND, description = "No environment has this identifier", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn get_environment(
    database: State<Database>,
    id: Path<EnvironmentId>,
) -> Result<Json<EnvironmentRecord>, ErrorResponse> {
    crud::get::<Environment>(database, id).await
}

/// Changes the fields the body holds and keeps the others. An empty JSON object changes nothing and answers the
/// environment as it is.
#[utoipa::path(
    patch,
    path = "/api/environments/{id}",
    tag = "environments",
    params(("id" = EnvironmentId, Path, description = "The environment's identifier")),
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
    id: Path<EnvironmentId>,
    patch: Json<EnvironmentPatch>,
) -> Result<Json<EnvironmentRecord>, ErrorResponse> {
    crud::update::<Environment>(database, id, patch).await
}

/// Deletes an environment for good.
#[utoipa::path(
    delete,
    path = "/api/environments/{id}",
    tag = "environments",
    params(("id" = EnvironmentId, Path, description = "The environment's identifier")),
    responses(
        (status = NO_CONTENT, description = "The environment is deleted"),
        (status = NOT_FOUND, description = "No environment has this identifier", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn delete_environment(
    database: State<Database>,
    id: Path<EnvironmentId>,
) -> Result<StatusCode, ErrorResponse> {
    crud::delete::<Environment>(database, id).await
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
        assert_eq!(
            list["next"],
            Value::Null,
            "without a limit, every environment is one last page"
        );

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

        assert_eq!(list, json!({ "records": [], "next": null }));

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
    async fn environments_are_read_page_by_page_each_once(pool: PgPool) {
        let ids: Vec<i64> = sqlx::query_scalar(
            "INSERT INTO environments (name, electricity_price, usage, labour_rate) \
             SELECT 'Environment ' || n, 0.2, 0.5, 20 FROM generate_series(1, 40) AS n RETURNING id",
        )
        .fetch_all(&pool)
        .await
        .unwrap();
        let app = TestApp::new(pool);
        let mut read = Vec::new();
        let mut sizes = Vec::new();
        let mut uri = "/api/environments?limit=15".to_owned();

        loop {
            let (status, page) = app.get(&uri).await;

            assert_eq!(status, StatusCode::OK, "{uri}");

            let records = page["records"].as_array().unwrap();

            sizes.push(records.len());
            read.extend(records.iter().map(|record| record["id"].as_i64().unwrap()));

            if page["next"].is_null() {
                break;
            }

            uri = format!("/api/environments?limit=15&after={}", page["next"]);
        }

        assert_eq!(sizes, [15, 15, 10]);
        assert_eq!(read, ids, "every environment is read once, in identifier order");
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn a_cursor_skips_nothing_while_environments_are_added_and_deleted(pool: PgPool) {
        let app = TestApp::new(pool);
        let mut ids = Vec::new();

        for name in ["Lorient", "Brest", "Vannes", "Quimper"] {
            let (_, created) = app.json("POST", "/api/environments", &environment(name)).await;

            ids.push(created["id"].clone());
        }

        let (_, first) = app.get("/api/environments?limit=2").await;

        assert_eq!(first["next"], ids[1]);

        app.delete(&format!("/api/environments/{}", ids[1])).await;
        app.delete(&format!("/api/environments/{}", ids[2])).await;

        let (_, added) = app.json("POST", "/api/environments", &environment("Rennes")).await;

        let (status, last) = app
            .get(&format!("/api/environments?limit=2&after={}", first["next"]))
            .await;

        let read: Vec<_> = last["records"]
            .as_array()
            .unwrap()
            .iter()
            .map(|record| record["id"].clone())
            .collect();

        assert_eq!(status, StatusCode::OK);
        assert_eq!(read, [ids[3].clone(), added["id"].clone()]);
        assert_eq!(last["next"], Value::Null);
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn invalid_page_parameters_are_rejected_as_invalid_input(pool: PgPool) {
        let app = TestApp::new(pool);

        for query in ["limit=15&after=unknown", "after=1", "limit=0", "limit=101", "limit=ten"] {
            let (status, error) = app.get(&format!("/api/environments?{query}")).await;

            assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{query}");
            assert_eq!(error["code"], "invalid_input", "{query}");
        }
    }
}
