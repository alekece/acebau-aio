//! The harness route tests send requests through.

use std::path::Path;

use acebau_database::Database;
use axum::{
    Router,
    body::Body,
    http::{HeaderMap, Request, StatusCode, header},
};
use http_body_util::BodyExt;
use serde_json::Value;
use sqlx::PgPool;
use tempfile::TempDir;
use tower::ServiceExt;

use crate::{
    FilesConfig,
    api::ApiState,
    files::Files,
    routes::{Routes, events::Events},
};

/// The API's router, answering requests in process, with its storage in a directory of its own.
pub struct TestApp {
    router: Router,
    storage_dir: TempDir,
}

impl TestApp {
    /// The API over the database of `pool`, whose event streams receive nothing.
    pub fn new(pool: PgPool) -> Self {
        Self::with_events(Database::from(pool), Events::unwatched())
    }

    /// The API over the database of `pool`, whose event streams receive its changes.
    pub async fn watching(pool: PgPool) -> Self {
        let database = Database::from(pool);
        let events = Events::watch(database.clone()).await.unwrap();

        Self::with_events(database, events)
    }

    /// The API over `database`, sending `events`.
    fn with_events(database: Database, events: Events) -> Self {
        let storage_dir = TempDir::new().unwrap();
        let files = Files::open(
            database.clone(),
            &FilesConfig {
                storage_dir: storage_dir.path().to_owned(),
                max_file_size: "1 KiB".parse().unwrap(),
                orphan_retention: "1 h".parse().unwrap(),
            },
        )
        .unwrap();

        Self {
            router: Routes::default().into_router(ApiState {
                database,
                files,
                events,
            }),
            storage_dir,
        }
    }

    /// The directory the API keeps the content of files in.
    pub fn storage_dir(&self) -> &Path {
        self.storage_dir.path()
    }

    /// The API over a database it never connects to, for requests that do not reach it.
    pub fn without_database() -> Self {
        Self::new(PgPool::connect_lazy("postgres://localhost/unused").unwrap())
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

    /// Sends `content` as a file named `name` in a multipart form with `method`.
    pub async fn upload(&self, method: &str, uri: &str, name: &str, content: &[u8]) -> (StatusCode, Value) {
        let (status, _, body) = self.send(Self::upload_request(method, uri, name, content)).await;

        (status, body)
    }

    /// A request sending `content` as a file named `name` in a multipart form with `method`.
    pub fn upload_request(method: &str, uri: &str, name: &str, content: &[u8]) -> Request<Body> {
        let boundary = "acebau-test-boundary";
        let mut body = format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{name}\"\r\n\
             Content-Type: application/octet-stream\r\n\r\n"
        )
        .into_bytes();

        body.extend_from_slice(content);
        body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());

        Request::builder()
            .method(method)
            .uri(uri)
            .header(
                header::CONTENT_TYPE,
                format!("multipart/form-data; boundary={boundary}"),
            )
            .body(Body::from(body))
            .unwrap()
    }

    /// Gets `uri`, answering its body as bytes.
    pub async fn download(&self, uri: &str) -> (StatusCode, HeaderMap, Vec<u8>) {
        let request = Request::get(uri).body(Body::empty()).unwrap();
        let response = self.router.clone().oneshot(request).await.unwrap();
        let status = response.status();
        let headers = response.headers().clone();
        let body = response.into_body().collect().await.unwrap().to_bytes();

        (status, headers, body.to_vec())
    }

    /// Gets `uri`, answering its body as it streams.
    pub async fn stream(&self, uri: &str) -> (StatusCode, HeaderMap, Body) {
        let request = Request::get(uri).body(Body::empty()).unwrap();
        let response = self.router.clone().oneshot(request).await.unwrap();

        (response.status(), response.headers().clone(), response.into_body())
    }

    pub async fn delete(&self, uri: &str) -> (StatusCode, Value) {
        let (status, _, body) = self.send(Request::delete(uri).body(Body::empty()).unwrap()).await;

        (status, body)
    }

    /// The path of the built-in referential `builtin`, such as `/api/referentials/3` for `material_category`.
    pub async fn referential(&self, builtin: &str) -> String {
        let (status, referentials) = self.get("/api/referentials").await;

        assert_eq!(status, StatusCode::OK, "{referentials}");

        let referential = referentials
            .as_array()
            .unwrap()
            .iter()
            .find(|referential| referential["builtin"] == builtin)
            .unwrap();

        format!("/api/referentials/{}", referential["id"])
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
