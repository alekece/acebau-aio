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

## Backup and recovery rehearsal

No live job is installed. From the repository root on a trusted development machine with Python 3.9+,
curl and local Docker, run `cargo build --locked --bin acebau-api` then `python3 deploy/rehearse-recovery.py`.
Use the default Cargo target directory. The test starts its own loopback API and PostgreSQL instances.
It uses synthetic data and a network-disabled container as a second host. It exercises a one-shot timer and
the backup contents. It cannot prove physical separation, remote access, alert delivery or recurring execution.

Expect a failed transfer on the second tick followed by `OK`. The test checks the source again, stops it,
reads both exported workbooks from the first copy and restores into a fresh instance. It compares both books,
correction history, the filed and current declaration sources, and the linked proof bytes.
Any unexpected failure exits nonzero. Temporary data and containers are discarded on normal exit.

### Before enabling a schedule

Have the owner confirm the following operating plan and test the actual destination and alerts with synthetic
data first. Leave scheduling disabled until then.

- Run nightly at 02:00 UTC. Use a dedicated encrypted backup store on a separate host and account outside the
  application host's failure domain. Record its address and recovery contact in the private operations inventory.
  Authenticate the destination and encrypt transfers. Give the backup account create-only access to new copies.
  Keep restore access and decryption keys with the owner, recoverable independently of the application host.
- Keep 30 daily and 12 month-end copies under immutable retention. Keep the last verified copy through failures.
  Confirm the retention period against the business's archiving needs before any expiration.
- Report failure or a missing completion by 04:00 UTC to the owner through independent monitoring. Include run ID,
  time and failed step only. Investigate, rerun and verify before clearing the alert.

### Capture one generation

1. Block external traffic and MCP access, stop other writers and drain in-flight writes. Keep the API available
   privately for reads. Hold this pause across **all** captures. A database snapshot alone cannot synchronize files
   and spreadsheets. Resume service even on failure once local capture stops.
2. In private staging, take a custom-format `pg_dump -Fc` of the application database, copy the entire storage
   volume preserving keys and fetch `GET /api/receipts/export` and `GET /api/purchases/export` without filters.
   Check both XLSX files open. Record UTC time, PostgreSQL and application versions, book totals and checksums
   of all artifacts in a protected manifest. Keep credentials out of the bundle.
3. Transfer to a fresh generation. Verify against the manifest before marking complete. On error leave it
   unpublished, report failure and retain earlier generations.

### Restore away from the live instance

1. Select the latest trusted complete generation, verify checksums and open the spreadsheets. Stop on any
   discrepancy. Use a new isolated host with no route to live services, fresh credentials, empty storage and
   an empty database of the recorded PostgreSQL version. Never reuse live volumes, configuration or endpoints.
2. With the application stopped, restore the dump with `pg_restore --single-transaction` into that database
   as the matching owner. Restore storage under the original keys with access for the API service account.
   Start the recorded API version privately against these copies only.
3. Compare totals with the manifest and exports, inspect original and corrected entries and filed snapshots,
   then download linked originals and replacements and check their bytes against storage. Record the result
   and recovery point. Repeat quarterly. Any cutover needs a separate owner decision.
