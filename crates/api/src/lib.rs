//! REST API of the Acebau back office. Every route is described in an OpenAPI document, from which the web app
//! generates its client types.

mod config;
mod health;

use std::{io, net::SocketAddr, path::Path};

use acebau_database::{Database, DatabaseError};
use axum::{Router, http::StatusCode, routing::any};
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
use utoipa::{OpenApi, openapi::OpenApi as OpenApiDocument};
use utoipa_axum::{router::OpenApiRouter, routes};

pub use crate::config::ApiConfig;

/// The API failed to start or stopped on an error.
#[derive(Debug, Error)]
pub enum ApiError {
    #[error("cannot open the database")]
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

/// A started API, listening and connected to its database.
pub struct Api {
    listener: TcpListener,
    router: Router,
}

impl Api {
    /// Connects to the database and starts listening.
    pub async fn init(config: ApiConfig) -> Result<Self, ApiError> {
        let database = Database::connect(&config.database_url).await?;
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

    /// Serves requests until the process receives Ctrl-C or SIGTERM, then lets running requests finish.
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

    fn router(database: Database) -> Router {
        let (router, _) = Self::routes().split_for_parts();

        router.layer(TraceLayer::new_for_http()).with_state(database)
    }

    /// Serves the built web app next to the API. Unknown pages fall back to `index.html` so the app's own router
    /// can resolve them; unknown API routes still answer 404.
    fn with_web_app(router: Router, web_dir: &Path) -> Router {
        let web_app = ServeDir::new(web_dir).fallback(ServeFile::new(web_dir.join("index.html")));

        router
            .route("/api/{*path}", any(|| async { StatusCode::NOT_FOUND }))
            .fallback_service(web_app)
    }
}

#[cfg(test)]
mod tests {
    use std::{fs, path::PathBuf};

    use axum::{body::Body, http::Request};
    use http_body_util::BodyExt;
    use serde_json::{Value, json};
    use sqlx::PgPool;
    use tower::ServiceExt;

    use super::*;

    impl Api {
        async fn get(router: Router, uri: &str) -> (StatusCode, Value) {
            let request = Request::get(uri).body(Body::empty()).unwrap();
            let response = router.oneshot(request).await.unwrap();
            let status = response.status();
            let body = response.into_body().collect().await.unwrap().to_bytes();

            (status, serde_json::from_slice(&body).unwrap_or(Value::Null))
        }
    }

    #[sqlx::test]
    async fn health_is_ok_when_the_database_answers(pool: PgPool) {
        let router = Api::router(Database::from(pool));

        let (status, body) = Api::get(router, "/api/health").await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(body, json!({ "status": "ok" }));
    }

    #[sqlx::test]
    async fn health_is_unavailable_when_the_database_does_not_answer(pool: PgPool) {
        pool.close().await;
        let router = Api::router(Database::from(pool));

        let (status, body) = Api::get(router, "/api/health").await;

        assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(body, json!({ "status": "unavailable" }));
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
        let (api_status, _) = Api::get(router, "/api/unknown").await;

        assert_eq!(page.status(), StatusCode::OK);
        assert_eq!(api_status, StatusCode::NOT_FOUND);
    }

    #[test]
    fn openapi_document_is_up_to_date() {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../web/src/lib/api/openapi.json");
        let committed = fs::read_to_string(&path).unwrap_or_default();
        let current = Api::openapi().to_pretty_json().unwrap() + "\n";

        assert!(
            committed == current,
            "{} is outdated: run `just openapi`",
            path.display()
        );
    }
}
