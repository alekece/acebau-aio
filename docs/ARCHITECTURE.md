# Architecture

A modular monolith: one Rust API process, one PostgreSQL database and one Svelte web app, shipped as one container
image. This document records the decisions that shape the code; the [specification](SPECIFICATION.md) says what
the application does.

```text
Browser ── Svelte app ──┐
                        ├── REST + OpenAPI ── acebau-api ── acebau-database ── PostgreSQL
AI assistant ── MCP ────┘
```

## Crates

All Rust code lives under `crates/` in one Cargo workspace. A crate is added when a screen needs it, not ahead.

- `acebau-api`: the HTTP server. Axum routes, their OpenAPI description, configuration and the serving of the
  built web app. It is the only crate that knows HTTP.
- `acebau-database`: the connection pool, migrations and queries. A `Repository<E>` trait, implemented by hand for
  each entity, fetches, inserts, atomically patches and deletes `Record<E>` values. The database only accepts a
  `Validated<E>`, which is constructed after the entity's whole invariants have been checked.
- `acebau-unit`: exact quantities and money. A `Metric` or a `Ratio` carries its units in its type, enums
  implementing `Unit`, and is stored in its canonical units.
- `acebau-core`: the business rules, environments for now. Each `Entity`, such as `Environment`, has a generated
  patch type and one `Record<E>` storage wrapper holding its identifier beside flattened data. Fields enforce
  their own invariants; `Entity::validate` checks any cross-field rules and returns a private-token `Validated<E>`.
  A patch is chained as `patch.apply(entity).validate()` before persistence. Without HTTP; its `serde`, `sqlx`
  and `utoipa` features read, store and describe its types.

Planned: an MCP server exposing the same operations as the REST API.

## API

- REST with JSON under `/api`. [utoipa](https://github.com/juhaku/utoipa) describes every route from the Rust code.
- The API serves its OpenAPI document at `/api/openapi.json`, and a copy is committed as
  `web/src/lib/api/openapi.json`. The web app's client types are generated from it with
  [openapi-typescript](https://openapi-ts.dev/) and called through
  [openapi-fetch](https://openapi-ts.dev/openapi-fetch/). `pnpm --dir web openapi` regenerates both; a test and CI
  reject stale files, so the Rust code stays the single source of the API's shape.
- `POST` creates a record and `PATCH` changes only the fields its body holds.
- Standard CRUD handlers are generic over `Entity`, `Entity::Patch`, `Record<E>` and `Repository<E>`; resource
  modules retain their OpenAPI contracts and can use custom handlers when they need filtered reads or separate
  calculated view types.
- Route handlers stay thin: they convert input and output and delegate to domain operations, which the MCP server
  will reuse.
- Every failed request under `/api` answers with the same error body: a stable `code` that the web app
  translates, and in debug builds a `context` of details for developers. Error causes are logged, never sent to
  the client.

## Web app

SvelteKit in single-page mode with `adapter-static`. In production the API serves the built files and falls back
to `index.html` for every page; in development Vite serves the app and proxies `/api` to the API. Server-side
rendering is not used: the app has one user and no public pages. Printed pieces are previewed in 3D with
[three.js](https://threejs.org) and its 3MF loader.

## Data

- PostgreSQL 19, accessed through SQLx.
- Money and quantities are exact `NUMERIC` values. The unit is carried by the Rust type, not the column name.
  A quantity is stored in the smallest unit of its dimension; a ratio uses the smallest numerator unit over the
  largest denominator unit (€/kg, €/h, €/kWh), so converting an input only ever multiplies.
- A priced item stores its current price, and every price change, including the first, appends a dated row to
  its price history.
- Migrations run at startup, one per new table. A change to a table that no deployed release has included edits
  the migration that created it, so a development database may need to be recreated; once a deployed release
  includes a table, its creating migration never changes and a new migration changes it. Destructive changes need
  an explicit command.
- Files, such as the 3MF models of printed pieces, are stored on disk in a directory set in the configuration (a
  Docker volume in production), with their metadata in the database. The API serves them.

## Configuration and deployment

- Settings come from a TOML file read through
  [clap-config-fallback](https://crates.io/crates/clap-config-fallback); `config.example.toml` shows every one, under
  a `[command.serve]` table for `acebau-api serve`. A flag overrides the file, and so does an environment
  variable, which exists but is not the recommended way.
- Every environment variable the application reads starts with `ACEBAU_`, so a variable set for another project
  can never change it. Only external tools keep their standard names: `DATABASE_URL` for sqlx's test harness and
  `RUST_LOG` for logging.
- The API listens on the loopback address by default. Authentication comes before any hosting outside the local
  network.
- The `Dockerfile` builds one image with the API and the web app; `compose.yaml` runs it with PostgreSQL.
  Continuous deployment will reuse the photo-proofing project's pipeline once the application is hosted.

## Rejected for now

- GraphQL: REST routes described by OpenAPI are simpler, and map directly to MCP tools.
- A generic CRUD macro generating persistence and API code: business operations are not CRUD, and the generated
  code hid the rules.
- Modules enabled by Cargo features, and installations serving several activities: one brand uses this
  application.
