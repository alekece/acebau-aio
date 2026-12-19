use std::{net::SocketAddr, process::Stdio, time::Duration};

use axum::{Json, Router, http::StatusCode, routing::get};
use rmcp::{
    RoleClient, ServiceExt, model::CallToolRequestParams, service::RunningService,
    transport::StreamableHttpClientTransport,
};
use serde_json::json;
use tokio::{
    io::{AsyncBufReadExt, BufReader, join},
    net::TcpListener,
    process::Command,
    time::timeout,
};

const TEST_TIMEOUT: Duration = Duration::from_secs(30);

/// An API that answers every supplier read with the error body of a missing record.
struct MissingSupplierApi;

impl MissingSupplierApi {
    async fn server_command() -> eyre::Result<Command> {
        let listener = TcpListener::bind("127.0.0.1:0").await?;
        let address = listener.local_addr()?;

        let api = Router::new().route(
            "/api/suppliers/{supplier_id}",
            get(|| async { (StatusCode::NOT_FOUND, Json(json!({ "code": "not_found" }))) }),
        );

        tokio::spawn(async move { axum::serve(listener, api).await });

        let mut command = Command::new(env!("CARGO_BIN_EXE_acebau-mcp"));
        command
            .arg("--api-url")
            .arg(format!("http://{address}"))
            .kill_on_drop(true);

        Ok(command)
    }

    async fn assert_read_fails(client: &RunningService<RoleClient, ()>) -> eyre::Result<()> {
        let arguments = serde_json::Map::from_iter([("supplier_id".to_owned(), json!(1))]);

        let result = client
            .call_tool(CallToolRequestParams::new("get_supplier").with_arguments(arguments))
            .await?;

        assert_eq!(result.is_error, Some(true));
        assert_eq!(
            result.structured_content,
            Some(json!({ "status": 404, "body": { "code": "not_found" } }))
        );

        Ok(())
    }
}

#[tokio::test]
async fn a_client_over_stdio_gets_the_api_answer_as_a_tool_error() {
    timeout(TEST_TIMEOUT, async {
        let mut server = MissingSupplierApi::server_command()
            .await
            .unwrap()
            .arg("stdio")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();

        let client_io = join(server.stdout.take().unwrap(), server.stdin.take().unwrap());

        let client = ().serve(client_io).await.unwrap();

        MissingSupplierApi::assert_read_fails(&client).await.unwrap();
        client.cancel().await.unwrap();

        assert!(server.wait().await.unwrap().success());
    })
    .await
    .expect("stdio server did not finish in time");
}

#[tokio::test]
async fn a_client_over_http_gets_the_api_answer_as_a_tool_error() {
    timeout(TEST_TIMEOUT, async {
        let mut server = MissingSupplierApi::server_command()
            .await
            .unwrap()
            .args([
                "http",
                "--host",
                "127.0.0.1",
                "--port",
                "0",
                "--allowed-hosts",
                "127.0.0.1",
            ])
            .env("RUST_LOG", "acebau_mcp::server=info")
            .env("NO_COLOR", "1")
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();

        let mut logs = BufReader::new(server.stderr.take().unwrap()).lines();

        let listening = logs.next_line().await.unwrap().expect("server exited before listening");
        let (_, address) = listening.rsplit_once("address=").expect(&listening);
        let address: SocketAddr = address.parse().expect(&listening);
        let transport = StreamableHttpClientTransport::from_uri(format!("http://{address}/mcp"));
        let client = ().serve(transport).await.unwrap();

        MissingSupplierApi::assert_read_fails(&client).await.unwrap();

        let signal = Command::new("kill")
            .args(["-TERM", &server.id().unwrap().to_string()])
            .status()
            .await
            .unwrap();

        assert!(signal.success());
        assert!(server.wait().await.unwrap().success());
    })
    .await
    .expect("HTTP server did not finish in time");
}
