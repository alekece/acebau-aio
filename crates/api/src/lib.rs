//! REST API of the Acebau back office, described by an OpenAPI document.

mod config;
mod json;
mod path;
mod response;
mod routes;

use std::{io, net::SocketAddr, path::Path};

use acebau_database::{Database, DatabaseError};
use axum::{
    Router,
    routing::{any, get},
};
use thiserror::Error;
use tokio::{
    net::TcpListener,
    signal::{
        self,
        unix::{SignalKind, signal},
    },
};
use tower_http::{
    services::{ServeDir, ServeFile},
    trace::TraceLayer,
};
use url::Url;
use utoipa::{OpenApi, openapi::OpenApi as OpenApiDocument};
use utoipa_axum::{router::OpenApiRouter, routes};

pub use crate::config::ApiConfig;
use crate::{
    json::Json,
    response::ErrorResponse,
    routes::{environments, health, models},
};

/// The API failed to start or stopped on an error.
#[derive(Debug, Error)]
pub enum ApiError {
    /// The message never shows the URL, which may hold a password.
    #[error("invalid database URL")]
    DatabaseUrl(#[source] url::ParseError),
    #[error("database error")]
    Database(#[from] DatabaseError),
    #[error("cannot listen on {address}")]
    Bind {
        address: SocketAddr,
        #[source]
        source: io::Error,
    },
    #[error("cannot install the stop signal handler")]
    Signal(#[source] io::Error),
    #[error("server stopped on an error")]
    Serve(#[source] io::Error),
}

#[derive(OpenApi)]
#[openapi(info(title = "Acebau API", description = "Back office of the Acebau design brand."))]
struct ApiDoc;

/// An API ready to serve requests.
pub struct Api {
    listener: TcpListener,
    router: Router,
}

impl Api {
    /// Prepares everything the API needs and starts listening.
    pub async fn init(config: ApiConfig) -> Result<Self, ApiError> {
        let database_url = Url::parse(&config.database_url).map_err(ApiError::DatabaseUrl)?;
        let database = Database::connect(&database_url).await?;
        let address = SocketAddr::new(config.host, config.port);

        let listener = TcpListener::bind(address)
            .await
            .map_err(|source| ApiError::Bind { address, source })?;

        let router = match config.web_dir {
            Some(web_dir) => Self::with_web_app(Self::router(database), &web_dir),
            None => Self::router(database),
        };

        Ok(Self { listener, router })
    }

    /// Serves requests until the process is asked to stop, then lets running requests finish.
    pub async fn run(self) -> Result<(), ApiError> {
        let mut terminate = signal(SignalKind::terminate()).map_err(ApiError::Signal)?;

        let shutdown = async move {
            tokio::select! {
                _ = signal::ctrl_c() => {}
                _ = terminate.recv() => {}
            }
        };

        if let Ok(address) = self.listener.local_addr() {
            tracing::info!(%address, "listening");
        }

        axum::serve(self.listener, self.router)
            .with_graceful_shutdown(shutdown)
            .await
            .map_err(ApiError::Serve)
    }

    /// The OpenAPI document describing every route.
    pub fn openapi() -> OpenApiDocument {
        Self::routes().into_openapi()
    }

    fn routes() -> OpenApiRouter<Database> {
        OpenApiRouter::with_openapi(ApiDoc::openapi())
            .routes(routes!(health::health))
            .routes(routes!(
                environments::list_environments,
                environments::create_environment
            ))
            .routes(routes!(
                environments::get_environment,
                environments::update_environment,
                environments::delete_environment
            ))
            .routes(routes!(models::list_models, models::create_model))
            .routes(routes!(models::get_model, models::update_model, models::delete_model))
    }

    /// Every route of the API, its OpenAPI document included.
    fn router(database: Database) -> Router {
        let (router, openapi) = Self::routes().split_for_parts();

        router
            .route("/api/openapi.json", get(|| async { Json(openapi) }))
            .method_not_allowed_fallback(|| async { ErrorResponse::method_not_allowed() })
            .fallback(|| async { ErrorResponse::not_found() })
            .layer(TraceLayer::new_for_http())
            .with_state(database)
    }

    /// Serves the built web app next to the API: any page outside the API opens the app.
    fn with_web_app(router: Router, web_dir: &Path) -> Router {
        let web_app = ServeDir::new(web_dir).fallback(ServeFile::new(web_dir.join("index.html")));
        let not_found = any(|| async { ErrorResponse::not_found() });

        router
            .route("/api", not_found.clone())
            .route("/api/", not_found.clone())
            .route("/api/{*path}", not_found)
            .fallback_service(web_app)
    }
}

#[cfg(test)]
mod tests {
    use std::{error::Error, fs, path::PathBuf};

    use axum::{
        body::Body,
        http::{HeaderMap, Request, StatusCode, header},
    };
    use http_body_util::BodyExt;
    use serde_json::{Value, json};
    use sqlx::PgPool;
    use tower::ServiceExt;

    use super::*;

    impl Api {
        async fn get(router: Router, uri: &str) -> (StatusCode, Value) {
            let (status, _, body) = Self::send(router, Request::get(uri).body(Body::empty()).unwrap()).await;

            (status, body)
        }

        async fn json(router: Router, method: &str, uri: &str, body: &Value) -> (StatusCode, Value) {
            let request = Request::builder()
                .method(method)
                .uri(uri)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(body.to_string()))
                .unwrap();

            let (status, _, body) = Self::send(router, request).await;

            (status, body)
        }

        async fn delete(router: Router, uri: &str) -> (StatusCode, Value) {
            let (status, _, body) = Self::send(router, Request::delete(uri).body(Body::empty()).unwrap()).await;

            (status, body)
        }

        async fn send(router: Router, request: Request<Body>) -> (StatusCode, HeaderMap, Value) {
            let response = router.oneshot(request).await.unwrap();
            let status = response.status();
            let headers = response.headers().clone();
            let body = response.into_body().collect().await.unwrap().to_bytes();

            (status, headers, serde_json::from_slice(&body).unwrap_or(Value::Null))
        }
    }

    #[sqlx::test]
    async fn health_is_ok_when_the_database_answers(pool: PgPool) {
        let router = Api::router(Database::from(pool));

        let (status, body) = Api::get(router, "/api/health").await;

        assert_eq!(status, StatusCode::NO_CONTENT);
        assert_eq!(body, Value::Null);
    }

    #[sqlx::test]
    async fn health_is_unavailable_when_the_database_does_not_answer(pool: PgPool) {
        pool.close().await;

        let router = Api::router(Database::from(pool));

        let (status, body) = Api::get(router, "/api/health").await;

        assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(body["code"], "unavailable");
    }

    /// A valid environment body named `name`, without its optional fixed costs.
    fn environment(name: &str) -> Value {
        json!({
            "name": name,
            "electricity_price": "0.2016",
            "utilization": "0.35",
            "labour_rate": "20",
        })
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn environments_are_created_listed_read_updated_and_deleted(pool: PgPool) {
        let router = Api::router(Database::from(pool));
        let lorient = environment(" Local Lorient ");

        let (status, created) = Api::json(router.clone(), "POST", "/api/environments", &lorient).await;

        assert_eq!(status, StatusCode::CREATED);
        assert_eq!(created["name"], "Local Lorient");
        assert_eq!(created["electricity_price"], "0.2016");
        assert_eq!(created["utilization"], "0.35");
        assert_eq!(created["fixed_costs"], "0");
        assert_eq!(created["labour_rate"], "20");

        let atelier = environment("Atelier maison");
        let (status, _) = Api::json(router.clone(), "POST", "/api/environments", &atelier).await;

        assert_eq!(status, StatusCode::CREATED);

        let (status, list) = Api::get(router.clone(), "/api/environments").await;
        let names: Vec<_> = list
            .as_array()
            .unwrap()
            .iter()
            .map(|item| item["name"].clone())
            .collect();

        assert_eq!(status, StatusCode::OK);
        assert_eq!(names, ["Atelier maison", "Local Lorient"]);

        let uri = format!("/api/environments/{}", created["id"]);
        let changeset = json!({ "fixed_costs": "5400", "labour_rate": "22.50" });

        let (status, updated) = Api::json(router.clone(), "PATCH", &uri, &changeset).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(updated["fixed_costs"], "5400");
        assert_eq!(updated["labour_rate"], "22.50");
        assert_eq!(updated["name"], "Local Lorient", "fields left out keep their value");
        assert_eq!(updated["electricity_price"], "0.2016");

        let (status, unchanged) = Api::json(router.clone(), "PATCH", &uri, &json!({})).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(unchanged, updated, "an empty changeset changes nothing");

        let (status, read) = Api::get(router.clone(), &uri).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(read, updated);

        let (status, body) = Api::delete(router.clone(), &uri).await;

        assert_eq!(status, StatusCode::NO_CONTENT);
        assert_eq!(body, Value::Null);

        let (status, body) = Api::get(router, &uri).await;

        assert_eq!(status, StatusCode::NOT_FOUND);
        assert_eq!(body["code"], "not_found");
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn invalid_environments_are_rejected_as_invalid_input(pool: PgPool) {
        let router = Api::router(Database::from(pool));
        let invalid_values = [
            ("name", json!("  ")),
            ("name", json!("Local\u{0}Lorient")),
            ("electricity_price", json!("-0.01")),
            ("electricity_price", json!(0.18)),
            ("electricity_price", json!("cheap")),
            ("utilization", json!("0")),
            ("utilization", json!("1.01")),
            ("utilization", json!("1.00000000000000000000000000001")),
            ("fixed_costs", json!("-1")),
        ];
        let mut invalid = Vec::new();

        for (field, value) in invalid_values.iter().cloned().chain([("labour_rate", json!(null))]) {
            let mut body = environment("Local Lorient");

            body[field] = value;
            invalid.push(body);
        }

        for body in &invalid {
            let (status, error) = Api::json(router.clone(), "POST", "/api/environments", body).await;

            assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
            assert_eq!(error["code"], "invalid_input", "{body}");
        }

        let request = Request::post("/api/environments")
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from("{"))
            .unwrap();
        let (status, _, error) = Api::send(router.clone(), request).await;

        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(error["code"], "invalid_input");

        let (_, list) = Api::get(router.clone(), "/api/environments").await;

        assert_eq!(list, json!([]));

        let atelier = environment("Atelier maison");
        let (_, created) = Api::json(router.clone(), "POST", "/api/environments", &atelier).await;
        let uri = format!("/api/environments/{}", created["id"]);

        for (field, value) in invalid_values {
            let changeset = json!({ field: value });
            let (status, error) = Api::json(router.clone(), "PATCH", &uri, &changeset).await;

            assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{changeset}");
            assert_eq!(error["code"], "invalid_input", "{changeset}");
        }

        let (_, read) = Api::get(router, &uri).await;

        assert_eq!(read, created, "a rejected changeset changes nothing");
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn rejected_input_is_not_reflected_in_error_context(pool: PgPool) {
        let router = Api::router(Database::from(pool));
        let mut invalid_body = environment("Local Lorient");
        let rejected_body = "do-not-echo-this-decimal";
        let rejected_path = "do-not-echo-this-identifier";

        invalid_body["electricity_price"] = json!(rejected_body);
        let (status, error) = Api::json(router.clone(), "POST", "/api/environments", &invalid_body).await;

        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(error["code"], "invalid_input");
        assert!(!error.to_string().contains(rejected_body));

        let (status, error) = Api::get(router, &format!("/api/environments/{rejected_path}")).await;

        assert_eq!(status, StatusCode::NOT_FOUND);
        assert_eq!(error["code"], "not_found");
        assert!(!error.to_string().contains(rejected_path));
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn environment_names_are_unique(pool: PgPool) {
        let router = Api::router(Database::from(pool));
        let lorient = environment("Local Lorient");
        let spaced_lorient = environment(" Local Lorient ");
        let atelier = environment("Atelier maison");
        let (_, created) = Api::json(router.clone(), "POST", "/api/environments", &lorient).await;
        let (_, other) = Api::json(router.clone(), "POST", "/api/environments", &atelier).await;
        let (status, error) = Api::json(router.clone(), "POST", "/api/environments", &spaced_lorient).await;

        assert_eq!(status, StatusCode::CONFLICT);
        assert_eq!(error["code"], "name_taken");

        let rename = json!({ "name": "Local Lorient" });
        let uri = format!("/api/environments/{}", other["id"]);
        let (status, error) = Api::json(router.clone(), "PATCH", &uri, &rename).await;

        assert_eq!(status, StatusCode::CONFLICT);
        assert_eq!(error["code"], "name_taken");

        let uri = format!("/api/environments/{}", created["id"]);
        let (status, _) = Api::json(router, "PATCH", &uri, &rename).await;

        assert_eq!(status, StatusCode::OK, "an environment keeps its own name");
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn unknown_environments_are_not_found(pool: PgPool) {
        let router = Api::router(Database::from(pool));

        for uri in ["/api/environments/1", "/api/environments/unknown"] {
            let (get_status, get_error) = Api::get(router.clone(), uri).await;
            let (patch_status, patch_error) = Api::json(router.clone(), "PATCH", uri, &json!({})).await;
            let (delete_status, delete_error) = Api::delete(router.clone(), uri).await;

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
        let router = Api::router(Database::from(pool));
        let h2d = model(" Bambu Lab ", " H2D ");

        let (status, created) = Api::json(router.clone(), "POST", "/api/models", &h2d).await;

        assert_eq!(status, StatusCode::CREATED);
        assert_eq!(created["brand"], "Bambu Lab");
        assert_eq!(created["name"], "H2D");
        assert_eq!(created["power"], "200");
        assert_eq!(created["lifetime"], "21900");
        assert_eq!(created["maintenance"], "0");

        for body in [model("Prusa", "MK3S+"), model("Bambu Lab", "P1S")] {
            let (status, _) = Api::json(router.clone(), "POST", "/api/models", &body).await;

            assert_eq!(status, StatusCode::CREATED);
        }

        let (status, list) = Api::get(router.clone(), "/api/models").await;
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
        let changeset = json!({ "maintenance": "165.50" });

        let (status, updated) = Api::json(router.clone(), "PATCH", &uri, &changeset).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(updated["maintenance"], "165.50");
        assert_eq!(updated["power"], "200", "fields left out keep their value");
        assert_eq!(updated["name"], "H2D");

        let (status, unchanged) = Api::json(router.clone(), "PATCH", &uri, &json!({})).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(unchanged, updated, "an empty changeset changes nothing");

        let (status, read) = Api::get(router.clone(), &uri).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(read, updated);

        let (status, body) = Api::delete(router.clone(), &uri).await;

        assert_eq!(status, StatusCode::NO_CONTENT);
        assert_eq!(body, Value::Null);

        let (status, body) = Api::get(router, &uri).await;

        assert_eq!(status, StatusCode::NOT_FOUND);
        assert_eq!(body["code"], "not_found");
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn invalid_models_are_rejected_as_invalid_input(pool: PgPool) {
        let router = Api::router(Database::from(pool));
        let invalid_values = [
            ("brand", json!(" ")),
            ("brand", json!("Bambu\u{0}Lab")),
            ("name", json!("")),
            ("name", json!("H2\u{0}D")),
            ("power", json!("0")),
            ("power", json!(200)),
            ("lifetime", json!("-1")),
            ("lifetime", json!("1.00000000000000000000000000001")),
            ("maintenance", json!("-0.01")),
        ];
        let mut invalid = Vec::new();

        for (field, value) in invalid_values.iter().cloned().chain([("power", json!(null))]) {
            let mut body = model("Bambu Lab", "H2D");

            body[field] = value;
            invalid.push(body);
        }

        for body in &invalid {
            let (status, error) = Api::json(router.clone(), "POST", "/api/models", body).await;

            assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
            assert_eq!(error["code"], "invalid_input", "{body}");
        }

        let (_, list) = Api::get(router.clone(), "/api/models").await;

        assert_eq!(list, json!([]));

        let h2d = model("Bambu Lab", "H2D");
        let (_, created) = Api::json(router.clone(), "POST", "/api/models", &h2d).await;
        let uri = format!("/api/models/{}", created["id"]);

        for (field, value) in invalid_values {
            let changeset = json!({ field: value });
            let (status, error) = Api::json(router.clone(), "PATCH", &uri, &changeset).await;

            assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{changeset}");
            assert_eq!(error["code"], "invalid_input", "{changeset}");
        }

        let (_, read) = Api::get(router, &uri).await;

        assert_eq!(read, created, "a rejected changeset changes nothing");
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn model_brands_and_names_are_unique_together(pool: PgPool) {
        let router = Api::router(Database::from(pool));
        let h2d = model("Bambu Lab", "H2D");
        let creality = model("Creality", "H2D");
        let (_, created) = Api::json(router.clone(), "POST", "/api/models", &h2d).await;
        let (status, other) = Api::json(router.clone(), "POST", "/api/models", &creality).await;

        assert_eq!(status, StatusCode::CREATED, "another brand may use the same name");

        let spaced_h2d = model(" Bambu Lab ", " H2D ");
        let (status, error) = Api::json(router.clone(), "POST", "/api/models", &spaced_h2d).await;

        assert_eq!(status, StatusCode::CONFLICT);
        assert_eq!(error["code"], "name_taken");

        let rebrand = json!({ "brand": "Bambu Lab" });
        let uri = format!("/api/models/{}", other["id"]);
        let (status, error) = Api::json(router.clone(), "PATCH", &uri, &rebrand).await;

        assert_eq!(status, StatusCode::CONFLICT);
        assert_eq!(error["code"], "name_taken");

        let uri = format!("/api/models/{}", created["id"]);
        let (status, _) = Api::json(router, "PATCH", &uri, &rebrand).await;

        assert_eq!(status, StatusCode::OK, "a model keeps its own brand and name");
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn unknown_models_are_not_found(pool: PgPool) {
        let router = Api::router(Database::from(pool));

        for uri in ["/api/models/1", "/api/models/unknown"] {
            let (get_status, get_error) = Api::get(router.clone(), uri).await;
            let (patch_status, patch_error) = Api::json(router.clone(), "PATCH", uri, &json!({})).await;
            let (delete_status, delete_error) = Api::delete(router.clone(), uri).await;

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

    #[tokio::test]
    async fn web_app_serves_its_index_for_unknown_pages_but_not_for_unknown_api_routes() {
        let web_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src/tests/web");
        let pool = PgPool::connect_lazy("postgres://localhost/unused").unwrap();
        let router = Api::with_web_app(Api::router(Database::from(pool)), &web_dir);

        let page = router
            .clone()
            .oneshot(Request::get("/machines").body(Body::empty()).unwrap())
            .await
            .unwrap();

        assert_eq!(page.status(), StatusCode::OK);

        for uri in ["/api", "/api/", "/api/unknown"] {
            let (status, body) = Api::get(router.clone(), uri).await;

            assert_eq!(status, StatusCode::NOT_FOUND, "{uri}");
            assert_eq!(body["code"], "not_found", "{uri}");
        }
    }

    #[tokio::test]
    async fn routing_errors_use_the_shared_error_body_with_or_without_the_web_app() {
        let web_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src/tests/web");
        let pool = PgPool::connect_lazy("postgres://localhost/unused").unwrap();
        let api_only = Api::router(Database::from(pool));
        let with_web_app = Api::with_web_app(api_only.clone(), &web_dir);

        for router in [api_only, with_web_app] {
            let (status, body) = Api::get(router.clone(), "/api/unknown").await;

            assert_eq!(status, StatusCode::NOT_FOUND);
            assert_eq!(body["code"], "not_found");

            let request = Request::post("/api/health").body(Body::empty()).unwrap();
            let (status, headers, body) = Api::send(router, request).await;

            assert_eq!(status, StatusCode::METHOD_NOT_ALLOWED);
            assert_eq!(body["code"], "method_not_allowed");
            assert!(headers.contains_key(header::ALLOW));
        }
    }

    #[tokio::test]
    async fn openapi_document_is_served() {
        let pool = PgPool::connect_lazy("postgres://localhost/unused").unwrap();
        let router = Api::router(Database::from(pool));

        let (status, body) = Api::get(router, "/api/openapi.json").await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(body, serde_json::to_value(Api::openapi()).unwrap());
    }

    #[tokio::test]
    async fn invalid_database_url_errors_never_show_the_url() {
        let config = ApiConfig {
            host: [127, 0, 0, 1].into(),
            port: 0,
            database_url: "postgres://acebau:secret-password@localhost:notaport/acebau".to_owned(),
            web_dir: None,
        };

        let Err(error) = Api::init(config).await else {
            panic!("an invalid database URL must be rejected");
        };

        let mut messages = vec![error.to_string()];
        let mut source = error.source();

        while let Some(cause) = source {
            messages.push(cause.to_string());
            source = cause.source();
        }

        assert!(
            messages.iter().all(|message| !message.contains("secret-password")),
            "{messages:?}"
        );
    }

    #[test]
    fn openapi_document_is_up_to_date() {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../web/src/lib/api/openapi.json");
        let committed = fs::read_to_string(&path).unwrap_or_default();
        let current = Api::openapi().to_pretty_json().unwrap() + "\n";

        assert!(
            committed == current,
            "{} is outdated: run `pnpm --dir web openapi`",
            path.display()
        );
    }
}
