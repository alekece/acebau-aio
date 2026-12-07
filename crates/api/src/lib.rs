//! REST API of the Acebau back office, described by an OpenAPI document.

mod config;
mod response;
mod routes;

use std::{io, net::SocketAddr, path::Path};

use acebau_database::{Database, DatabaseError};
use axum::{
    Json, Router,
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
use crate::{response::ErrorResponse, routes::health};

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
        let router = Self::router(database);
        let router = match config.web_dir {
            Some(web_dir) => Self::with_web_app(router, &web_dir),
            None => router,
        };

        Ok(Self { listener, router })
    }

    /// Serves requests until the process is asked to stop (Ctrl-C or SIGTERM), then lets running requests finish.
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
        OpenApiRouter::with_openapi(ApiDoc::openapi()).routes(routes!(health::health))
    }

    /// The API's routes, including `/api/openapi.json`, which serves the OpenAPI document. Unknown routes and
    /// unsupported methods answer with the shared error body too.
    fn router(database: Database) -> Router {
        let (router, openapi) = Self::routes().split_for_parts();

        router
            .route("/api/openapi.json", get(|| async { Json(openapi) }))
            .method_not_allowed_fallback(|| async { ErrorResponse::method_not_allowed() })
            .fallback(|| async { ErrorResponse::not_found() })
            .layer(TraceLayer::new_for_http())
            .with_state(database)
    }

    /// Serves the built web app next to the API. Unknown pages fall back to `index.html` so the app's own router
    /// can resolve them; unknown API routes still answer 404.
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
    use serde_json::Value;
    use sqlx::PgPool;
    use tower::ServiceExt;

    use super::*;

    impl Api {
        async fn get(router: Router, uri: &str) -> (StatusCode, Value) {
            let (status, _, body) = Self::send(router, Request::get(uri).body(Body::empty()).unwrap()).await;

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
