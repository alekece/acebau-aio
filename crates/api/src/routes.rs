//! Every route of the API, one module per resource.

pub mod crud;
pub mod environments;
pub mod health;
pub mod machine_models;
pub mod machines;

use acebau_database::Database;
use axum::{Router, extract::FromRef, routing::get};
use tower_http::trace::TraceLayer;
use utoipa::{OpenApi, openapi::OpenApi as OpenApiDocument};
use utoipa_axum::{router::OpenApiRouter, routes};

use crate::{config::MachineSettings, json::Json, response::ErrorResponse};

#[derive(OpenApi)]
#[openapi(info(title = "Acebau API", description = "Back office of the Acebau design brand."))]
struct ApiDoc;

/// What the routes share: the database and the settings of the machines' figures.
#[derive(Clone, FromRef)]
pub(crate) struct AppState {
    pub(crate) database: Database,
    pub(crate) settings: MachineSettings,
}

/// Every route of the API and its OpenAPI description.
pub struct Routes(OpenApiRouter<AppState>);

impl Default for Routes {
    fn default() -> Self {
        Self(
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
                )),
        )
    }
}

impl Routes {
    /// The OpenAPI document describing every route.
    pub fn openapi(self) -> OpenApiDocument {
        self.0.into_openapi()
    }

    /// The router serving every route over `state`, the OpenAPI document and the shared error answers included.
    pub(crate) fn into_router(self, state: AppState) -> Router {
        let (router, openapi) = self.0.split_for_parts();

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
    use std::{fs, path::PathBuf};

    use axum::{
        body::Body,
        http::{Request, StatusCode, header},
    };

    use super::*;
    use crate::testing::TestApp;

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
        assert_eq!(body, serde_json::to_value(Routes::default().openapi()).unwrap());
    }

    #[test]
    fn openapi_document_is_up_to_date() {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../web/src/lib/api/openapi.json");
        let committed = fs::read_to_string(&path).unwrap_or_default();
        let current = Routes::default().openapi().to_pretty_json().unwrap() + "\n";

        assert!(
            committed == current,
            "{} is outdated: run `pnpm --dir web openapi`",
            path.display()
        );
    }
}
