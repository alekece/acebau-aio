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

- `acebau-api`: the HTTP server. Axum routes and their OpenAPI description, configuration and the serving of the
  built web app. It is the only crate that knows HTTP.
- `acebau-database`: the data model and its persistence. Its `models` hold each `Entity`, such as `Environment`,
  with a typed identifier so identifiers of different tables never mix, a generated patch type and one `Record<E>`
  wrapper holding the identifier beside flattened data, read straight from queries. Its `types` hold the field
  types that carry an invariant, such as `NonBlank`, `NonNegative` and `Percentage`; fields enforce their own
  invariants, `Entity::validate` checks the entity's own rules, such as an environment's usage above 0, and
  returns a `Validated<E>` that only this crate can build. Deserializing a `Validated<E>` validates the entity, so
  the API rejects an invalid body when extracting it. It also holds the migrations and a `Database` handle over
  the connection pool or a transaction; repositories are implemented once for either, and a multi-step operation
  begins a transaction on it, which becomes a savepoint inside a caller's transaction. A `ReadOnlyRepository<T>`
  trait finds and fetches the records of an entity or of an `Expanded<E, M>`, an entity with metadata read beside
  it, such as a machine with its model and environment; a `Record<T>` lends the methods of its value. The
  `Repository<E>` trait, implemented by hand for each entity, adds inserts, patches and deletes. An insert takes
  a `Validated<E>`; an update takes a patch, locks the row in a transaction, then applies the patch and validates
  the merged entity there before writing it. Its `serde` and `utoipa` features read, write and describe its types.
- `acebau-unit`: exact quantities and money. A `Metric` or a `Ratio` carries its units in its type, enums
  implementing `Unit`, and is stored in its canonical units. A calculation runs on `Exact` values, rounding only
  its result, to ten decimal places, when a decimal cannot hold it.

Calculations on the data model, such as a machine's hourly cost, live with it in `acebau-database`. Planned: an
MCP server exposing the same operations as the REST API.

## API

- REST with JSON under `/api`. [utoipa](https://github.com/juhaku/utoipa) describes every route from the Rust code.
- The API serves its OpenAPI document at `/api/openapi.json`, and a copy is committed as
  `web/src/lib/api/openapi.json`. The web app's client types are generated from it with
  [openapi-typescript](https://openapi-ts.dev/) and called through
  [openapi-fetch](https://openapi-ts.dev/openapi-fetch/). `pnpm --dir web openapi` regenerates both; a test and CI
  reject stale files, so the Rust code stays the single source of the API's shape.
- `POST` creates a record and `PATCH` changes only the fields its body holds.
- Standard CRUD handlers are generic over `Entity`, `Entity::Patch`, `Record<E>` and `Repository<E>`; resource
  modules retain their OpenAPI contracts and can use their own handlers, holding no logic, when they call an
  entity's own repository operations.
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
