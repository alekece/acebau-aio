# Acebau

![Status: under development](https://img.shields.io/badge/status-under%20development-orange)

Back office of the Acebau design brand. It replaces the spreadsheets used to describe machines, parts and
products, calculate what each product really costs, and later follow stock, production, orders and
administration. AI assistants will use it through an MCP server.

## Current state

The project restarted from scratch; the first prototype is archived under the `v0` tag. The foundation is in
place: a REST API with its OpenAPI description, a PostgreSQL database and a web app that shows whether the API
is available. Screens come next, one at a time, in the order of the [specification](docs/SPECIFICATION.md#screens).

## Run

The whole app runs in Docker:

```sh
docker compose up --build
```

Then open [localhost:8080](http://localhost:8080).

To develop, you also need Rust and Node 24 with pnpm. Copy `.env.example` to `.env` and start the database:

```sh
docker compose up -d --wait database
```

Then run the API, which reads `ACEBAU_DATABASE_URL` from `.env`, and the web app, each in its own terminal:

```sh
set -a; . ./.env; set +a; cargo run --bin acebau-api -- serve   # API on http://127.0.0.1:8080
pnpm --dir web install && pnpm --dir web dev                     # web app on http://localhost:5173, reloads on save
```

The API's description is served at `/api/openapi.json`.

## Documentation

- [Specification](docs/SPECIFICATION.md): what the application does and the rules already decided.
- [Architecture](docs/ARCHITECTURE.md): the technical decisions.
- [Agent instructions](AGENTS.md) and [review instructions](REVIEW.md): how changes are made and reviewed.
