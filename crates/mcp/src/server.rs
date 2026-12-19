use std::{net::SocketAddr, sync::Arc};

use axum::Router;
use rmcp::{
    ServiceExt,
    transport::streamable_http_server::{
        StreamableHttpServerConfig, StreamableHttpService, session::local::LocalSessionManager,
    },
};
use rmcp_openapi::{
    Server,
    spec::{Filter, Filters},
};
use tokio::{
    io::{join, stdin, stdout},
    net::TcpListener,
    signal::{
        self,
        unix::{SignalKind, signal},
    },
};
use url::Url;

use crate::{
    config::{HttpConfig, Transport},
    openapi::ApiDocument,
};

/// The operations sending or returning a file's content.
const FILE_CONTENT_OPERATIONS: [&str; 2] = ["upload_file", "download_file"];

/// An MCP server with one tool per operation of the Acebau API, named after its operation ID, except those sending or
/// returning a file's content, which a tool cannot carry intact. A tool calls the API and returns its answer; a failed
/// request is a tool error carrying the API's error body.
pub struct McpServer(Server);

impl McpServer {
    /// A server with the tools of every operation of the API, calling the API at `api_url`. Fails when the API's
    /// OpenAPI description cannot be turned into tools.
    pub fn new(api_url: Url) -> eyre::Result<Self> {
        let document = ApiDocument::new()?;
        let error_body = document.error_body();

        let filters = Filters {
            tags: None,
            methods: None,
            operations_id: Some(Filter::Exclude(FILE_CONTENT_OPERATIONS.map(str::to_owned).into())),
        };

        let mut server = Server::builder()
            .openapi_spec(document.into())
            .base_url(api_url)
            .filters(filters)
            .response_transformer(Arc::new(error_body))
            .build();

        server.load_openapi_spec()?;

        Ok(Self(server))
    }

    /// Serves MCP over `transport`. Over HTTP, it refuses a request addressed to a host the configuration does not
    /// allow or sent from a browser page, which carries an `Origin`. Fails when the HTTP address cannot be listened on.
    pub async fn serve(self, transport: Transport) -> eyre::Result<()> {
        match transport {
            Transport::Http(config) => config.serve(self.0).await?,
            Transport::Stdio => {
                self.0.serve(join(stdin(), stdout())).await?.waiting().await?;
            }
        }

        Ok(())
    }
}

impl HttpConfig {
    /// Serves MCP at `/mcp` until the process receives SIGINT or SIGTERM.
    async fn serve(self, server: Server) -> eyre::Result<()> {
        let listener = TcpListener::bind(SocketAddr::new(self.host, self.port)).await?;
        let mut terminate = signal(SignalKind::terminate())?;

        let transport = StreamableHttpServerConfig::default()
            .with_allowed_hosts(&self.allowed_hosts)
            .enforce_origin_validation();

        // Ends the open event streams too, which would otherwise keep the server from stopping.
        let cancellation = transport.cancellation_token.clone();

        let service = StreamableHttpService::new(
            move || Ok(server.clone()),
            LocalSessionManager::default().into(),
            transport,
        );

        let shutdown = async move {
            tokio::select! {
                _ = signal::ctrl_c() => {}
                _ = terminate.recv() => {}
            }

            cancellation.cancel();
        };

        tracing::info!(address = %listener.local_addr()?, "listening");
        axum::serve(listener, Router::new().nest_service("/mcp", service))
            .with_graceful_shutdown(shutdown)
            .await?;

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

    #[test]
    fn every_api_operation_but_those_of_file_contents_is_a_tool() {
        let server = McpServer::calling("http://127.0.0.1:8080");
        let openapi = serde_json::to_value(Routes::default().openapi()).unwrap();

        let mut operations: Vec<String> = openapi["paths"]
            .as_object()
            .unwrap()
            .values()
            .flat_map(|path| path.as_object().unwrap().values())
            .filter_map(|operation| operation["operationId"].as_str().map(str::to_owned))
            .filter(|operation| !FILE_CONTENT_OPERATIONS.contains(&operation.as_str()))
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
