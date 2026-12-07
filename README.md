# Acebau

![Status: under development](https://img.shields.io/badge/status-under%20development-orange)

Back office of the Acebau design brand. It replaces the spreadsheets used to describe machines, parts and
products, calculate what each product really costs, and later follow stock, production, orders and
administration. AI assistants will use it through an MCP server.

## Current state

The project restarted from scratch; the first prototype is archived under the `v0` tag. The foundation is in
place: a REST API with its OpenAPI description, a PostgreSQL database and a web app that shows whether both
answer. Screens come next, one at a time, in the order of the [specification](docs/SPECIFICATION.md#screens).

## Run

Needs Docker, Rust, Node 24 with pnpm, and [just](https://github.com/casey/just).

```sh
cp .env.example .env
just database   # PostgreSQL in Docker
just api        # API on http://127.0.0.1:8080
just web        # web app on http://localhost:5173
```

`docker compose up --build` instead runs the whole app at [localhost:8080](http://localhost:8080).
`just check` runs every check CI runs.

## Documentation

- [Specification](docs/SPECIFICATION.md): what the application does and the rules already decided.
- [Architecture](docs/ARCHITECTURE.md): the technical decisions.
- [Agent instructions](AGENTS.md) and [review instructions](REVIEW.md): how changes are made and reviewed.
