use std::net::SocketAddr;

use acebau_database::Database;
use axum::{Router, extract::FromRef, routing::get};
use tokio::{
    net::TcpListener,
    signal::{
        self,
        unix::{SignalKind, signal},
    },
};
use tower_http::trace::TraceLayer;
use url::Url;
use utoipa::{OpenApi, openapi::OpenApi as OpenApiDocument};
use utoipa_axum::{router::OpenApiRouter, routes};

use crate::{
    ApiConfig, Error,
    config::MachineSettings,
    json::Json,
    response::ErrorResponse,
    routes::{environments, health, machine_models, machines},
};

#[derive(OpenApi)]
#[openapi(info(title = "Acebau API", description = "Back office of the Acebau design brand."))]
struct ApiDoc;

/// What the routes share: the database and the settings of the machines' figures.
#[derive(Clone, FromRef)]
pub(crate) struct AppState {
    pub(crate) database: Database,
    pub(crate) settings: MachineSettings,
}

/// An API ready to serve requests.
pub struct Api {
    listener: TcpListener,
    router: Router,
}

impl Api {
    /// Prepares everything the API needs and starts listening.
    pub async fn init(config: ApiConfig) -> Result<Self, Error> {
        let database_url = Url::parse(&config.database_url).map_err(Error::DatabaseUrl)?;
        let database = Database::connect_with(&database_url, config.database.into()).await?;
        let settings = config.machine_settings();
        let address = SocketAddr::new(config.host, config.port);

        let listener = TcpListener::bind(address)
            .await
            .map_err(|source| Error::Bind { address, source })?;

        Ok(Self::new(listener, AppState { database, settings }))
    }

    /// An API serving `state` on `listener`.
    fn new(listener: TcpListener, state: AppState) -> Self {
        Self {
            listener,
            router: Self::router(state),
        }
    }

    /// Serves requests until the process is asked to stop, then lets running requests finish.
    pub async fn run(self) -> Result<(), Error> {
        let mut terminate = signal(SignalKind::terminate()).map_err(Error::Signal)?;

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
            .map_err(Error::Serve)
    }

    /// The OpenAPI document describing every route.
    pub fn openapi() -> OpenApiDocument {
        Self::routes().into_openapi()
    }

    fn routes() -> OpenApiRouter<AppState> {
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
            .routes(routes!(
                machine_models::list_machine_models,
                machine_models::create_machine_model
            ))
            .routes(routes!(
                machine_models::get_machine_model,
                machine_models::update_machine_model,
                machine_models::delete_machine_model
            ))
            .routes(routes!(machines::list_machines, machines::create_machine))
            .routes(routes!(
                machines::get_machine,
                machines::update_machine,
                machines::delete_machine
            ))
    }

    /// Every route of the API, its OpenAPI document included, over `state`.
    pub(crate) fn router(state: AppState) -> Router {
        let (router, openapi) = Self::routes().split_for_parts();

        router
            .route("/api/openapi.json", get(|| async { Json(openapi) }))
            .method_not_allowed_fallback(|| async { ErrorResponse::method_not_allowed() })
            .fallback(|| async { ErrorResponse::not_found() })
            .layer(TraceLayer::new_for_http())
            .with_state(state)
    }
}

#[cfg(test)]
mod tests {
    use std::{error::Error, fs, path::PathBuf};

    use acebau_database::models::{LifetimeWarning, OverheadFactor};
    use axum::{
        body::Body,
        http::{Request, StatusCode, header},
    };

    use super::*;
    use crate::{DatabaseConfig, testing::TestApp};

    #[tokio::test]
    async fn routing_errors_use_the_shared_error_body() {
        let app = TestApp::without_database();

        for uri in ["/api", "/api/", "/api/unknown", "/machines"] {
            let (status, body) = app.get(uri).await;

            assert_eq!(status, StatusCode::NOT_FOUND, "{uri}");
            assert_eq!(body["code"], "not_found", "{uri}");
        }

        let request = Request::post("/api/health").body(Body::empty()).unwrap();
        let (status, headers, body) = app.send(request).await;

        assert_eq!(status, StatusCode::METHOD_NOT_ALLOWED);
        assert_eq!(body["code"], "method_not_allowed");
        assert!(headers.contains_key(header::ALLOW));
    }

    #[tokio::test]
    async fn openapi_document_is_served() {
        let app = TestApp::without_database();

        let (status, body) = app.get("/api/openapi.json").await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(body, serde_json::to_value(Api::openapi()).unwrap());
    }

    #[tokio::test]
    async fn invalid_database_url_errors_never_show_the_url() {
        let config = ApiConfig {
            host: [127, 0, 0, 1].into(),
            port: 0,
            database_url: "postgres://acebau:secret-password@localhost:notaport/acebau".to_owned(),
            database: DatabaseConfig::default(),
            overhead_factor: OverheadFactor::default(),
            lifetime_warning: LifetimeWarning::default(),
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
