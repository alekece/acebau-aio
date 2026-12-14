# Architecture

A modular monolith: one Rust API process, one PostgreSQL database and one Svelte web app served by Caddy, shipped as
two container images. This document records the decisions that shape the code; the
[specification](SPECIFICATION.md) says what the application does.

```text
Browser ── Svelte app ──┐
                        ├── REST + OpenAPI ── acebau-api ── acebau-database ── PostgreSQL
AI assistant ── MCP ────┘
```

## Crates

All Rust code lives under `crates/` in one Cargo workspace.

- `acebau-api`: the HTTP server. Axum routes, their OpenAPI description and configuration. It is the only crate
  that knows HTTP.
- `acebau-database`: the data model and its persistence. Each entity has a typed identifier, so identifiers of
  different tables never mix, a type that creates it and a patch type: usually the entity itself and a generated
  patch, or types of their own when a client may give a referenced value by name, which the write resolves in its
  transaction. A stored value is read with its identifier beside its flattened data. A rule the schema can hold,
  such as a field taking the entries of one referential only, is held by the schema. Field types enforce their own
  invariants, and an entity checks the rules spanning its fields before it can be persisted, so the API rejects an
  invalid body when extracting it. It also holds the migrations.
  Repositories are written once for both the connection pool and a transaction; an operation of several steps runs
  in a transaction, which becomes a savepoint inside a caller's. Reads are separate from writes: an entity is read
  alone or expanded with what is read beside it, such as a machine with its model and environment, while writes
  apply to entities only. An update locks the row, applies the patch and checks the merged entity before writing
  it. Its `serde` and `utoipa` features read, write and describe its types.
- `acebau-storage`: the content of files, kept under opaque keys. It is independent of PostgreSQL, so it can move to
  another storage system, such as an object store, if needs evolve. The database holds only the files' metadata, and
  the API coordinates both: it keeps the content before the metadata referring to it commits, and deletes replaced
  content only after.
- `acebau-unit`: exact quantities and money. A quantity or a ratio carries its units in its type and is stored in
  its canonical units. A calculation runs on exact values, rounding only its result, to ten decimal places, when a
  decimal cannot hold it.

Calculations on the data model, such as a machine's hourly cost, live with it in `acebau-database`. Planned: an
MCP server exposing the same operations as the REST API.

## API

- REST with JSON under `/api`. [utoipa](https://github.com/juhaku/utoipa) describes every route from the Rust code.
- The API serves its OpenAPI document at `/api/openapi.json`, and the web app commits a copy. The web app's client
  types are generated from it with [openapi-typescript](https://openapi-ts.dev/) and called through
  [openapi-fetch](https://openapi-ts.dev/openapi-fetch/); a test and CI reject stale files, so the Rust code stays
  the single source of the API's shape.
- `POST` creates a record and `PATCH` changes only the fields its body holds.
- Plain create, read, update and delete routes share generic handlers. Each resource keeps its own OpenAPI
  contract, and its own handlers, holding no logic, when it needs operations of its own.
- Route handlers stay thin: they convert input and output and delegate to domain operations, which the MCP server
  will reuse.
- Every failed request under `/api` answers with the same error body: a stable `code` that the web app
  translates, and in debug builds a `context` of details for developers. Error causes are logged, never sent to
  the client.
- A request that changes data is refused when the browser's `Sec-Fetch-Site` header says a page of another origin
  sent it. A request without the header, such as from the CLI, passes, so the API needs no list of allowed origins.
  This relies on browsers reaching the app only over HTTPS or on `localhost`, the only addresses they send the
  header to.
- Change events: PostgreSQL triggers notify one shared `LISTEN` connection, and `/api/events` sends each changed
  record to every client as a server-sent event. A stream ends when changes may have been missed, and the client
  reloads its lists, rather than the API replaying them.

## Web app

SvelteKit in single-page mode with `adapter-static`. In production [Caddy](https://caddyserver.com) serves the
built files, falls back to `index.html` for every page and forwards `/api` to the API, which serves only the API;
in development Vite serves the app and proxies `/api` to the API. Server-side rendering is not used: the app has
one user and no public pages. 3MF and STL models are previewed in 3D with [three.js](https://threejs.org) and its
3MF and STL loaders, loaded only when a preview opens; STEP files are not previewed.

## Data

- PostgreSQL 19, accessed through SQLx.
- Money and quantities are exact `NUMERIC` values. The unit is carried by the Rust type, not the column name.
  A quantity is stored in the smallest unit of its dimension; a ratio uses the smallest numerator unit over the
  largest denominator unit (€/kg, €/h, €/kWh), so converting an input only ever multiplies.
- As text, such as in the configuration, a quantity is a number followed by its unit's symbols (`5 s`, `450 €/mo`).
- A priced item stores its current price, and every price change, including the first, appends a dated row to
  its price history.
- Migrations run at startup, one per new table. A change to a table that no deployed release has included edits
  the migration that created it, so a development database may need to be recreated; once a deployed release
  includes a table, its creating migration never changes and a new migration changes it. Destructive changes need
  an explicit command.
- Files, such as the 3MF models of printed pieces, are kept by `acebau-storage` on disk, in a directory set in the
  configuration (a Docker volume in production). The API serves them.

## Configuration and deployment

- Settings come from a TOML file read through
  [clap-config-fallback](https://crates.io/crates/clap-config-fallback); `config.example.toml` shows every one. A
  flag overrides the file, and so does an environment variable, which exists but is not the recommended way.
- Every environment variable the application reads starts with `ACEBAU_`, so a variable set for another project
  can never change it. Only external tools keep their standard names: `DATABASE_URL` for sqlx's test harness and
  `RUST_LOG` for logging.
- The API listens on the loopback address by default. Authentication comes before any hosting outside the local
  network.
- The `Dockerfile` builds the API image and `web/Dockerfile` a Caddy image with the built web app, listening on
  plain HTTP. `compose.yaml` runs both with PostgreSQL and publishes only the Caddy application service, on
  `127.0.0.1:8080`. PostgreSQL is also published on `127.0.0.1:5432` for development, while the API is reachable
  only inside Docker. `docker compose up --build` runs the whole app, while development runs the database alone
  and the API and Vite outside Docker.
  Continuous deployment will reuse the photo-proofing project's pipeline once the application is hosted.

## Rejected for now

- GraphQL: REST routes described by OpenAPI are simpler, and map directly to MCP tools.
- A generic CRUD macro generating persistence and API code: business operations are not CRUD, and the generated
  code hid the rules.
- Modules enabled by Cargo features, and installations serving several activities: one brand uses this
  application.
