//! The harness route tests send requests through.

use std::{num::NonZeroU16, path::Path};

use acebau_database::{Database, types::NonNegative};
use axum::{
    Router,
    body::Body,
    http::{HeaderMap, Request, StatusCode, header},
};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use sqlx::PgPool;
use tempfile::TempDir;
use tower::ServiceExt;

use crate::{FilesConfig, api::ApiState, export::ExportSlots, file::FileLibrary, routes::Routes};

/// The API's router, answering requests in process, with its storage in a directory of its own.
pub struct TestApp {
    router: Router,
    storage_dir: TempDir,
    pub exports: ExportSlots,
}

impl TestApp {
    pub async fn set_business_dates(&self, dates: Value) {
        let (status, saved) = self.json("PATCH", "/api/settings/business", &dates).await;

        assert_eq!(status, StatusCode::OK, "{saved}");
    }

    /// The API over the database of `pool`.
    pub fn new(pool: PgPool) -> Self {
        Self::with_file_limit(pool, "1 KiB")
    }

    pub fn with_file_limit(pool: PgPool, limit: &str) -> Self {
        let storage_dir = TempDir::new().unwrap();
        let database = Database::from(pool);

        let file_library = FileLibrary::open(
            database.clone(),
            &FilesConfig {
                storage_dir: storage_dir.path().to_owned(),
                max_file_size: NonNegative::new(limit.parse().unwrap()).unwrap(),
            },
        )
        .unwrap();

        let exports = ExportSlots::new(NonZeroU16::MIN);

        Self {
            router: Routes::default().into_router(ApiState {
                database,
                file_library,
                exports: exports.clone(),
            }),
            storage_dir,
            exports,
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
        let (status, _, body) = self.send_json(Request::get(uri).body(Body::empty()).unwrap()).await;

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

        let (status, _, body) = self.send_json(request).await;

        (status, body)
    }

    /// Sends `content` as a file named `name` in a multipart form with `method`.
    pub async fn upload(&self, method: &str, uri: &str, name: &str, content: &[u8]) -> (StatusCode, Value) {
        let (status, _, body) = self.send_json(Self::upload_request(method, uri, name, content)).await;

        (status, body)
    }

    /// Uploads a file named `name` holding `content`, checking it is received, and returns its identifier.
    pub async fn upload_file(&self, name: &str, content: &[u8]) -> Value {
        let (status, file) = self.upload("POST", "/api/files", name, content).await;

        assert_eq!(status, StatusCode::CREATED, "{file}");

        file["id"].clone()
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

    pub async fn delete(&self, uri: &str) -> (StatusCode, Value) {
        let (status, _, body) = self.send_json(Request::delete(uri).body(Body::empty()).unwrap()).await;

        (status, body)
    }

    pub async fn attach_filing_receipt(&self, declaration: &str) {
        let (status, proof) = self
            .upload(
                "POST",
                &format!("{declaration}/proofs/filing_receipt"),
                "return.pdf",
                b"%PDF-1.7 return",
            )
            .await;

        assert_eq!(status, StatusCode::CREATED, "{proof}");
    }

    pub async fn file_return(&self, declaration: &str, body: &Value) -> Value {
        self.attach_filing_receipt(declaration).await;
        self.create(&format!("{declaration}/filing"), body).await
    }

    /// Creates the record `body` at `uri`, checking it is created, and returns it.
    pub async fn create(&self, uri: &str, body: &Value) -> Value {
        let (status, created) = self.json("POST", uri, body).await;

        assert_eq!(status, StatusCode::CREATED, "{uri}: {created}");

        created
    }

    /// Creates the product Lamp Orbit `name`, its first version, made in a new environment named `name`, and a variant
    /// of the version without values. Returns the variant's path and the product, the version and the variant.
    pub async fn create_variant(&self, name: &str) -> (String, [Value; 3]) {
        let environment = json!({ "name": name, "electricity_price": "0.2", "usage": "0.5", "labour_rate": "20" });
        let environment = self.create("/api/environments", &environment).await;
        let product = json!({ "category": { "name": "Lamp" }, "collection": { "name": "Orbit" }, "name": name });
        let product = self.create("/api/products", &product).await;
        let versions_uri = format!("/api/products/{}/versions", product["id"]);
        let version = json!({ "labour_time": "1800", "environment_id": environment["id"] });
        let version = self.create(&versions_uri, &version).await;
        let variants_uri = format!("{versions_uri}/{}/variants", version["id"]);
        let variant = self.create(&variants_uri, &json!({ "values": [] })).await;

        (format!("{variants_uri}/{}", variant["id"]), [product, version, variant])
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

    /// The kind and identifier of each item deleting the item at `uri` touches, in the order the API lists them.
    pub async fn touched(&self, uri: &str) -> Vec<(String, i64)> {
        let (status, impact) = self.get(&format!("{uri}/deletion-impact")).await;

        assert_eq!(status, StatusCode::OK, "{impact}");

        impact
            .as_array()
            .unwrap()
            .iter()
            .map(|row| (row["kind"].as_str().unwrap().to_owned(), row["id"].as_i64().unwrap()))
            .collect()
    }

    /// Sends `request`, answering its body as bytes.
    pub async fn send(&self, request: Request<Body>) -> (StatusCode, HeaderMap, Vec<u8>) {
        let response = self.router.clone().oneshot(request).await.unwrap();
        let status = response.status();
        let headers = response.headers().clone();
        let body = response.into_body().collect().await.unwrap().to_bytes();

        (status, headers, body.to_vec())
    }

    /// Sends `request`, answering its JSON body, or null when the body is not JSON.
    pub async fn send_json(&self, request: Request<Body>) -> (StatusCode, HeaderMap, Value) {
        let (status, headers, body) = self.send(request).await;

        (status, headers, serde_json::from_slice(&body).unwrap_or(Value::Null))
    }
}
