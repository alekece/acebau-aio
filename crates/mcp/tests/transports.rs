use std::{io, net::SocketAddr, process::Stdio, time::Duration};

use axum::{
    Json, Router,
    extract::DefaultBodyLimit,
    http::{HeaderMap, StatusCode, header},
    routing::{get, post},
};
use rmcp::{
    RoleClient, ServiceExt,
    model::CallToolRequestParams,
    service::{RunningService, ServiceError},
    transport::StreamableHttpClientTransport,
};
use serde_json::{Value, json};
use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, BufReader, join},
    net::TcpListener,
    process::Command,
    time::timeout,
};

// One base64 field longer than rmcp's default message limit on either transport.
const LARGE_CONTENT_LEN: usize = 17 * 1024 * 1024;
const TEST_TIMEOUT: Duration = Duration::from_secs(30);

/// An API that receives one JSON file and answers every supplier read with an error.
struct TestApi;

impl TestApi {
    async fn server_command() -> io::Result<Command> {
        let listener = TcpListener::bind("127.0.0.1:0").await?;
        let address = listener.local_addr()?;

        let api = Router::new()
            .route(
                "/api/suppliers/{supplier_id}",
                get(|| async { (StatusCode::NOT_FOUND, Json(json!({ "code": "not_found" }))) }),
            )
            .route(
                "/api/files",
                post(|Json(file): Json<Value>| async move {
                    assert_eq!(file["name"], "Socle.3mf");
                    let content = file["content"].as_str().unwrap_or_default();

                    assert!(content == "/wD+" || content.len() == LARGE_CONTENT_LEN);

                    (StatusCode::CREATED, Json(json!({"id": 1, "name": file["name"]})))
                }),
            )
            .route(
                "/api/files/1/content",
                get(|headers: HeaderMap| async move {
                    assert_eq!(headers[header::ACCEPT], "application/json");

                    Json(json!({"name": "Socle.3mf", "content": "/wD+"}))
                }),
            )
            .layer(DefaultBodyLimit::max(LARGE_CONTENT_LEN + 1024));

        tokio::spawn(async move { axum::serve(listener, api).await });

        let mut command = Command::new(env!("CARGO_BIN_EXE_acebau-mcp"));
        command
            .arg("--api-url")
            .arg(format!("http://{address}"))
            .env("ACEBAU_MCP_MAX_MESSAGE_SIZE", "24 MiB")
            .kill_on_drop(true);

        Ok(command)
    }

    async fn assert_read_fails(client: &RunningService<RoleClient, ()>) -> Result<(), ServiceError> {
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

    async fn assert_file_calls(client: &RunningService<RoleClient, ()>) -> Result<(), ServiceError> {
        let file = json!({"name": "Socle.3mf", "content": "/wD+"});

        for body in [
            file.clone(),
            json!({"name": "Socle.3mf", "content": "A".repeat(LARGE_CONTENT_LEN)}),
        ] {
            let upload = CallToolRequestParams::new("upload_file")
                .with_arguments(serde_json::Map::from_iter([("request_body".to_owned(), body)]));

            let uploaded = client.call_tool(upload).await?;

            assert_ne!(uploaded.is_error, Some(true));
            assert_eq!(
                uploaded.structured_content,
                Some(json!({"status": 201, "body": {"id": 1, "name": "Socle.3mf"}}))
            );
        }

        let download = CallToolRequestParams::new("download_file")
            .with_arguments(serde_json::Map::from_iter([("file_id".to_owned(), json!(1))]));

        let downloaded = client.call_tool(download).await?;

        assert_ne!(downloaded.is_error, Some(true));
        assert_eq!(
            downloaded.structured_content,
            Some(json!({"status": 200, "body": file}))
        );

        Ok(())
    }
}

#[tokio::test]
async fn a_client_over_stdio_can_transfer_files_and_get_tool_errors() {
    timeout(TEST_TIMEOUT, async {
        let mut server = TestApi::server_command()
            .await
            .unwrap()
            .arg("stdio")
            .env("RUST_LOG", "info,rmcp::service=trace,rmcp_openapi::http_client=trace")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();

        let client_io = join(server.stdout.take().unwrap(), server.stdin.take().unwrap());
        let mut stderr = server.stderr.take().unwrap();

        let logs = tokio::spawn(async move {
            let mut logs = Vec::new();
            stderr.read_to_end(&mut logs).await.map(|_| logs)
        });

        let client = ().serve(client_io).await.unwrap();

        TestApi::assert_read_fails(&client).await.unwrap();
        TestApi::assert_file_calls(&client).await.unwrap();
        client.cancel().await.unwrap();

        assert!(server.wait().await.unwrap().success());

        let logs = logs.await.unwrap().unwrap();
        let logs = String::from_utf8_lossy(&logs);

        assert!(logs.contains("HTTP request completed"));
        assert!(!logs.contains("/wD+"));
    })
    .await
    .expect("stdio server did not finish in time");
}

#[tokio::test]
async fn a_client_over_http_can_transfer_files_and_get_tool_errors() {
    timeout(TEST_TIMEOUT, async {
        let mut server = TestApi::server_command()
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

        TestApi::assert_read_fails(&client).await.unwrap();
        TestApi::assert_file_calls(&client).await.unwrap();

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

#[tokio::test]
async fn a_message_size_must_be_a_positive_whole_number_of_bytes() {
    for size in ["0 B", "0.5 B", "1.5 B"] {
        let output = Command::new(env!("CARGO_BIN_EXE_acebau-mcp"))
            .args(["stdio", "--max-message-size", size])
            .stdin(Stdio::null())
            .output()
            .await
            .unwrap();

        assert!(!output.status.success());
        assert!(String::from_utf8_lossy(&output.stderr).contains("the message size must be at least one whole byte"));
    }
}
