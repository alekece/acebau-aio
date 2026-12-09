//! The harness route tests send requests through.

use std::path::PathBuf;

use acebau_database::{Database, models::MachineSettings};
use axum::{
    Router,
    body::Body,
    http::{HeaderMap, Request, StatusCode, header},
};
use http_body_util::BodyExt;
use serde_json::Value;
use sqlx::PgPool;
use tower::ServiceExt;

use crate::Api;

/// The API's router, answering requests in process.
pub struct TestApp {
    router: Router,
}

impl TestApp {
    /// The API over the database of `pool`, with the default settings.
    pub fn new(pool: PgPool) -> Self {
        Self::with_settings(pool, MachineSettings::default())
    }

    /// The API over the database of `pool`, calculating the machines' figures with `settings`.
    pub fn with_settings(pool: PgPool, settings: MachineSettings) -> Self {
        Self {
            router: Api::router(Database::from(pool), settings),
        }
    }

    /// The API over a database it never connects to, for requests that do not reach it.
    pub fn without_database() -> Self {
        Self::new(PgPool::connect_lazy("postgres://localhost/unused").unwrap())
    }

    /// This API serving the test web app beside it.
    pub fn with_web_app(self) -> Self {
        let web_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src/tests/web");

        Self {
            router: Api::with_web_app(self.router, &web_dir),
        }
    }

    pub async fn get(&self, uri: &str) -> (StatusCode, Value) {
        let (status, _, body) = self.send(Request::get(uri).body(Body::empty()).unwrap()).await;

        (status, body)
    }

    /// Sends `body` as JSON with `method`.
    pub async fn json(&self, method: &str, uri: &str, body: &Value) -> (StatusCode, Value) {
        let request = Request::builder()
            .method(method)
            .uri(uri)
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(body.to_string()))
            .unwrap();

        let (status, _, body) = self.send(request).await;

        (status, body)
    }

    pub async fn delete(&self, uri: &str) -> (StatusCode, Value) {
        let (status, _, body) = self.send(Request::delete(uri).body(Body::empty()).unwrap()).await;

        (status, body)
    }

    /// Sends `request`, answering its JSON body, or null when the body is not JSON.
    pub async fn send(&self, request: Request<Body>) -> (StatusCode, HeaderMap, Value) {
        let response = self.router.clone().oneshot(request).await.unwrap();
        let status = response.status();
        let headers = response.headers().clone();
        let body = response.into_body().collect().await.unwrap().to_bytes();

        (status, headers, serde_json::from_slice(&body).unwrap_or(Value::Null))
    }
}
