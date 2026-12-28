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

## Manual backup and isolated recovery

Build the Rust CLI with `cargo build --locked --release -p acebau-cli`. Run `target/release/acebau`
on the Docker host (Linux or macOS), with the staging Compose environment above.
Use a private, encrypted destination outside the checkout. Anyone who can read the backup can read
the full database and the stored documents. Give access only to the recovery operator.

```sh
database=$(docker compose -f deploy/compose.yml ps -q database)
api=$(docker compose -f deploy/compose.yml ps -q api)
target/release/acebau doctor "$database" "$api"
target/release/acebau backup create "$database" "$api" /path/to/existing/private-directory
```

The command prints the completed directory. Keep its PostgreSQL custom dump, file archive and
`SHA256SUMS` together. The dump and the list of referenced files share a database snapshot. Shared
files are copied once. Each file must match its recorded size and, when available, its SHA-256 digest.
If a file disappears during the copy, retry. Investigate repeated failures. Ignore any interrupted
`*.partial` directories. Deployment secrets, configuration and certificates need separate recovery.

`target/release/acebau storage check "$database" "$api"` reads the referenced files without taking a dump.
It reports unreferenced keys without deleting anything. Concurrent changes can cause temporary
discrepancies. Allow temporary disk space for one copy of the referenced files during a check.

Restore only a trusted backup. Checksums detect accidental damage. They cannot establish who supplied
the data. The command creates a new PostgreSQL 19 container with fresh anonymous volumes, no external
network and no published ports. Use `verify` to check the restored files against the restored database
and discard the copy. Use `restore` to keep it for inspection. It prints the ID once both restores succeed.

```sh
target/release/acebau backup verify /path/to/completed-directory
```

```sh
recovery=$(target/release/acebau backup restore /path/to/completed-directory) || exit 1
docker exec "$recovery" psql -U acebau -c 'SELECT count(*), sum(gross) FROM receipts'
docker exec "$recovery" psql -U acebau -c 'SELECT count(*) FROM declarations'
docker exec -u 10001 "$recovery" ls /var/lib/acebau/storage
```

Compare the books, corrections, declaration figures and linked file contents against the source
or known records. Once finished, `docker stop "$recovery"` **discards the isolated copy** and its
volumes. Keep the backup. Switching the live application to a recovered instance is a separate operation.
After an interruption, find remaining recovery containers with `docker ps --filter label=acebau.recovery=true`
and stop only the one belonging to your rehearsal.

Run `cargo test --locked -p acebau-cli` for a disposable rehearsal with synthetic records and the repository migrations.
It needs no staging environment. No daily job is installed. Before scheduling one, choose the off-host
destination, access and retention rules, and who receives alerts for failed or missing backups.
