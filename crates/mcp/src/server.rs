use std::{io, net::SocketAddr, num::NonZeroUsize, sync::Arc, time::Duration};

use axum::{
    Router,
    http::{HeaderValue, header},
};
use rmcp::{
    ServiceExt,
    service::{QuitReason, ServerInitializeError},
    transport::{
        async_rw::AsyncRwTransport,
        streamable_http_server::{
            StreamableHttpServerConfig, StreamableHttpService, session::local::LocalSessionManager,
        },
    },
};
use rmcp_openapi::Server;
use thiserror::Error;
use tokio::{
    io::{stdin, stdout},
    net::TcpListener,
    signal::{
        self,
        unix::{SignalKind, signal},
    },
    task::JoinError,
};
use url::Url;

use crate::{config::Transport, openapi::ApiDocument};

/// The MCP server could not start or stopped on an error.
#[derive(Debug, Error)]
pub enum McpServerError {
    #[error("cannot describe the Acebau API as OpenAPI")]
    ApiDocument(#[from] serde_json::Error),
    #[error("cannot load the Acebau API tools")]
    Tools(#[from] rmcp_openapi::Error),
    #[error("cannot listen on {address}")]
    Bind {
        address: SocketAddr,
        #[source]
        source: io::Error,
    },
    #[error("cannot install the stop signal handler")]
    Signal(#[source] io::Error),
    #[error("cannot serve MCP over HTTP")]
    Http(#[source] io::Error),
    #[error("cannot initialize MCP over stdio")]
    StdioInitialize(#[source] Box<ServerInitializeError>),
    #[error("MCP over stdio stopped on an error")]
    Stdio(#[from] JoinError),
}

/// An MCP server with one tool per operation of the Acebau API, named after its operation ID. A tool calls the API
/// and returns its answer. A failed request is a tool error carrying the API's error body.
pub struct McpServer(Server);

impl McpServer {
    /// A server with the tools of every operation of the API, calling the API at `api_url`. Fails when the API's
    /// OpenAPI description cannot be turned into tools.
    pub fn new(api_url: Url) -> Result<Self, McpServerError> {
        let document = ApiDocument::new()?;
        let error_body = document.error_body();

        let mut server = Server::builder()
            .openapi_spec(document.into())
            .base_url(api_url)
            .default_headers(
                [(header::ACCEPT, HeaderValue::from_static("application/json"))]
                    .into_iter()
                    .collect(),
            )
            .response_transformer(Arc::new(error_body))
            .build();

        server.load_openapi_spec()?;

        Ok(Self(server))
    }

    /// Serves MCP over `transport`. Over HTTP, it refuses a request addressed to a host the configuration does not
    /// allow or sent from a browser page, which carries an `Origin`. Fails when the transport cannot start or stops
    /// on an error.
    pub async fn serve(self, transport: Transport, max_message_bytes: NonZeroUsize) -> Result<(), McpServerError> {
        match transport {
            Transport::Http(config) => {
                let address = SocketAddr::new(config.host, config.port);

                let listener = TcpListener::bind(address)
                    .await
                    .map_err(|source| McpServerError::Bind { address, source })?;

                let mut terminate = signal(SignalKind::terminate()).map_err(McpServerError::Signal)?;

                let transport = StreamableHttpServerConfig::default()
                    .with_allowed_hosts(&config.allowed_hosts)
                    .with_max_request_body_bytes(max_message_bytes.get())
                    .enforce_origin_validation();

                // Ends the open event streams too, which would otherwise keep the server from stopping.
                let cancellation = transport.cancellation_token.clone();

                // A completed download may hold a full file in the SSE replay cache.
                let mut sessions = LocalSessionManager::default();
                sessions.session_config.completed_cache_ttl = Duration::ZERO;

                let service = StreamableHttpService::new(move || Ok(self.0.clone()), sessions.into(), transport);

                let shutdown = async move {
                    tokio::select! {
                        _ = signal::ctrl_c() => {}
                        _ = terminate.recv() => {}
                    }

                    cancellation.cancel();
                };

                if let Ok(address) = listener.local_addr() {
                    tracing::info!(%address, "listening");
                }

                axum::serve(listener, Router::new().nest_service("/mcp", service))
                    .with_graceful_shutdown(shutdown)
                    .await
                    .map_err(McpServerError::Http)?;
            }
            Transport::Stdio => {
                let transport = AsyncRwTransport::new(stdin(), stdout()).with_max_line_length(max_message_bytes.get());

                let service = self
                    .0
                    .serve(transport)
                    .await
                    .map_err(|source| McpServerError::StdioInitialize(Box::new(source)))?;

                if let QuitReason::JoinError(source) = service.waiting().await? {
                    return Err(source.into());
                }
            }
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use acebau_api::Routes;
    use serde_json::json;

    use super::*;

    impl McpServer {
        /// A server calling the API at `api_url`.
        fn calling(api_url: &str) -> Server {
            McpServer::new(api_url.parse().unwrap()).unwrap().0
        }
    }

    #[tokio::test]
    async fn http_reports_the_address_it_cannot_bind() {
        use crate::config::HttpConfig;

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let server = McpServer::new("http://127.0.0.1:8080".parse().unwrap()).unwrap();

        let transport = Transport::Http(HttpConfig {
            host: address.ip(),
            port: address.port(),
            allowed_hosts: vec!["127.0.0.1".to_owned()],
        });

        let error = server.serve(transport, NonZeroUsize::MIN).await.unwrap_err();

        assert!(matches!(error, McpServerError::Bind { address: failed, .. } if failed == address));
    }

    #[test]
    fn every_api_operation_is_a_tool() {
        let server = McpServer::calling("http://127.0.0.1:8080");
        let openapi = serde_json::to_value(Routes::default().openapi()).unwrap();

        let mut operations: Vec<String> = openapi["paths"]
            .as_object()
            .unwrap()
            .values()
            .flat_map(|path| path.as_object().unwrap().values())
            .filter_map(|operation| operation["operationId"].as_str().map(str::to_owned))
            .collect();

        let mut tools = server.get_tool_names();

        operations.sort();
        tools.sort();

        assert_eq!(tools, operations);
    }

    #[test]
    fn answers_conform_to_the_tool_schema_whether_the_request_succeeds_or_fails() {
        let server = McpServer::calling("http://127.0.0.1:8080");

        let schema = server
            .get_tool("get_supplier")
            .unwrap()
            .metadata
            .output_schema
            .clone()
            .unwrap();

        let validator = jsonschema::validator_for(&schema).unwrap();
        let found = json!({ "status": 200, "body": { "id": 1, "name": "Loft Depot" } });
        let missing = json!({ "status": 404, "body": { "code": "not_found" } });
        let unknown_code = json!({ "status": 404, "body": { "code": "lost" } });

        assert!(validator.is_valid(&found));
        assert!(validator.is_valid(&missing));
        assert!(!validator.is_valid(&unknown_code));
    }
}
