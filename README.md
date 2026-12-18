# Acebau

![Status: under development](https://img.shields.io/badge/status-under%20development-orange)

Back office of the Acebau design brand.

## Current state

The foundation is in place: a REST API with its OpenAPI description, a PostgreSQL database and a web app that
shows whether the API is available. Screens come next, one at a time, in the order of the
[specification](docs/SPECIFICATION.md#screens).

## Run

The whole app runs in Docker:

```sh
docker compose up --build
```

Then open [localhost:8080](http://localhost:8080), where Caddy serves the web app and forwards `/api` to the API.

When upgrading an existing Compose project from the former single `app` service, run this once to remove the
orphaned container that still owns port 8080:

```sh
docker compose up --build --remove-orphans
```

This keeps the existing database volume.

To develop, you also need Rust and Node 24 with pnpm. Copy `config.example.toml` to `config.toml` and start the
database:

If `config.toml` predates file storage, add the required `storage_dir` key from `config.example.toml` under
`[command.serve]` rather than overwriting your existing settings.

```sh
docker compose up -d --wait database
```

Then run the API and the web app, each in its own terminal:

```sh
cargo run --bin acebau-api -- --config config.toml serve   # API on http://127.0.0.1:8080
pnpm --dir web install && pnpm --dir web dev                # web app on http://localhost:5173, reloads on save
```

Vite serves the web app and forwards `/api` to the API.

The API's description is served at `/api/openapi.json`.

With Docker running, `pnpm --dir web test:e2e` builds the API and runs the browser tests. Suppliers tests use
their own PostgreSQL databases and file storage; they do not need a development stack or `config.toml`.

## Documentation

- [Specification](docs/SPECIFICATION.md): what the application does and the rules already decided.
- [Architecture](docs/ARCHITECTURE.md): the technical decisions.
- [Agent instructions](AGENTS.md) and [review instructions](REVIEW.md): how changes are made and reviewed.
