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
- `acebau-database`: the data model, its persistence and the migrations. A rule the schema can hold, such as a
  field taking the entries of one referential only, is held by the schema. Reads are separate from writes: an
  entity is read alone or expanded with what is read beside it, such as a machine with its model and environment,
  while writes apply to entities only.
- `acebau-storage`: the content of files, kept under opaque keys. It is independent of PostgreSQL, so it can move to
  another storage system, such as an object store, if needs evolve. The database holds only the files' metadata, and
  the API coordinates both: it keeps the content before the metadata referring to it commits, and deletes replaced
  content only after.
- `acebau-unit`: exact quantities and money. A calculation runs on exact values, rounding only its result, to ten
  decimal places, when a decimal cannot hold it.

Planned: an MCP server exposing the same operations as the REST API.

## API

- REST with JSON under `/api`. [utoipa](https://github.com/juhaku/utoipa) describes every route from the Rust code.
- The API serves its OpenAPI document at `/api/openapi.json`, and the web app commits a copy. The web app's client
  types are generated from it with [openapi-typescript](https://openapi-ts.dev/) and called through
  [openapi-fetch](https://openapi-ts.dev/openapi-fetch/), so the Rust code stays the single source of the API's
  shape.
- `POST` creates a record and `PATCH` changes only the fields its body holds.
- Plain create, read, update and delete routes share generic handlers. Each resource keeps its own OpenAPI
  contract, and its own handlers, holding no logic, when it needs operations of its own.
- Route handlers stay thin: they convert input and output and delegate to domain operations.
- In debug builds, a failed request's error body also carries a `context` of details for developers. Error causes
  are logged, never sent to the client.
- A request that changes data is refused when the browser's `Sec-Fetch-Site` header says a page of another origin
  sent it. A request without the header, such as from the CLI, passes, so the API needs no list of allowed origins.
  This relies on browsers reaching the app only over HTTPS or on `localhost`, the only addresses they send the
  header to.

## Web app

SvelteKit in single-page mode with `adapter-static`. In production [Caddy](https://caddyserver.com) serves the
built files, falls back to `index.html` for every page and forwards `/api` to the API, which serves only the API;
in development Vite serves the app and proxies `/api` to the API. Server-side rendering is not used: the app has
one user and no public pages. 3MF and STL models are previewed in 3D with [three.js](https://threejs.org) and its
3MF and STL loaders, loaded only when a preview opens; STEP files are not previewed.

## Data

- PostgreSQL 19, accessed through SQLx.
- A child addressed by its parent chain uses the same repository as a record addressed by its own identifier.
  Reads check membership in a repeatable-read snapshot without locking rows. Writes lock the parent chain before
  the child; a record under another parent is not found.
- Inserts and updates write whole rows. A patch first locks the stored row and applies the supplied fields.
  The write transaction provides any related data needed to validate the result. Unchanged variant values may
  predate an option; changed values must cover all the version's options that use values.
  Related writes, such as a copied recipe, commit or roll back with the row.
- Money and quantities are exact `NUMERIC` values.
- As text, such as in the configuration, a quantity is a number followed by its unit's symbols (`5 s`, `450 €/mo`).
- Migrations run at startup. Editing the migration of a table no deployed release has included means a
  development database may need to be recreated.
- Migrations hold only what carries data: tables, constraints and indexes. A query that several operations share
  lives in a SQL file of `acebau-database` rather than in a view.
- Files, such as the 3MF models of printed pieces, are kept by `acebau-storage` on disk, in a directory set in the
  configuration (a Docker volume in production). The API serves them.

## Configuration and deployment

- Settings come from a TOML file read through
  [clap-config-fallback](https://crates.io/crates/clap-config-fallback); `config.example.toml` shows every one. A
  flag overrides the file, and so does an environment variable, which exists but is not the recommended way.
- Every environment variable the application reads starts with `ACEBAU_`, so a variable set for another project
  can never change it. Only external tools keep their standard names: `DATABASE_URL` for sqlx's test harness and
  `RUST_LOG` for logging.
- The API listens on the loopback address by default.
- The `Dockerfile` builds the API image and `web/Dockerfile` a Caddy image with the built web app, listening on
  plain HTTP. `compose.yaml` runs both with PostgreSQL and publishes only the Caddy application service, on
  `127.0.0.1:8080`. PostgreSQL is also published on `127.0.0.1:5432` for development, while the API is reachable
  only inside Docker. `docker compose up --build` runs the whole app, while development runs the database alone
  and the API and Vite outside Docker.

## Rejected for now

- GraphQL: REST routes described by OpenAPI are simpler, and map directly to MCP tools.
- A generic CRUD macro generating persistence and API code: business operations are not CRUD, and the generated
  code hid the rules.
- Modules enabled by Cargo features, and installations serving several activities: one brand uses this
  application.
