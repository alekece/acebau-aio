# Staging stack

## Environment variables

| Variable | What it is |
| --- | --- |
| `POSTGRES_PASSWORD` | The database password. Secret. |
| `ACEBAU_DATABASE_URL` | `postgres://acebau:<password, URL-encoded>@database:5432/acebau`. Secret. |
| `ACEBAU_STAGING_HOST` | The host name or IP address the HTTPS certificate is issued for. |
| `ACEBAU_BIND_ADDRESS` | The address HTTPS listens on. |
| `ACEBAU_HTTPS_PORT` | Optional: the port HTTPS listens on, 443 by default. |
| `ACEBAU_MAX_FILE_SIZE` | Optional: the API's limit on decoded file size. |
| `ACEBAU_MCP_MAX_MESSAGE_SIZE` | Optional: the MCP server's limit on incoming messages, including any base64 content. |
| `RUST_LOG` | Optional: the MCP log filter, `info` by default. |
| `ACEBAU_DATABASE_VOLUME` | Optional: the database volume, `acebau-staging-database` by default. |
| `ACEBAU_STORAGE_VOLUME` | Optional: the stored files' volume, `acebau-staging-storage` by default. |
| `ACEBAU_CADDY_VOLUME` | Optional: Caddy's volume, `acebau-staging-caddy` by default. |

Keep `rmcp` and `rmcp_openapi` at `info` when debugging the MCP server, for example with
`RUST_LOG=acebau_mcp=debug,rmcp=info,rmcp_openapi=info`. Verbose dependency logs can include tool arguments and
responses, including file content.

## Volumes

Created on the first start under these names, then reused.

- `acebau-staging-database`, or `ACEBAU_DATABASE_VOLUME`: the database.
- `acebau-staging-storage`, or `ACEBAU_STORAGE_VOLUME`: the content of stored files.
- `acebau-staging-caddy`, or `ACEBAU_CADDY_VOLUME`: Caddy's data, with its certificate authority.

## Configuration files

- `config.toml`: the API's settings; its database URL comes from `ACEBAU_DATABASE_URL`.
- `Caddyfile`: the HTTPS proxy's configuration, for `ACEBAU_STAGING_HOST`.
