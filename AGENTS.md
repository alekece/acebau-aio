# Acebau

Back office of the Acebau design brand: catalogue and costing, stock, 3D-printing production and administration,
replacing the brand's spreadsheets. A Rust REST API over PostgreSQL serves a Svelte app, and an MCP server will
let AI assistants use the same operations. Product scope lives in the [specification](docs/SPECIFICATION.md),
technical decisions in the [architecture](docs/ARCHITECTURE.md).

Make the smallest change that fully solves the problem without sacrificing readability or useful tests. Follow
existing abstractions; don't introduce speculative ones. A clear issue needs no separate brainstorming, design or
plan approval: ask only when a missing decision would change the outcome. Screens are the exception: agree a
screen's section of the specification with the maintainer before building it.

## Commands

- Setup: copy `.env.example` to `.env`. `just database` starts PostgreSQL; `just api` and `just web` run the API
  and the web app at `localhost:5173`. `docker compose up --build` runs the whole app at `localhost:8080`.
- Format: `cargo +nightly fmt --all` (nightly is required for import grouping) and `pnpm --dir web format`.
- Lint: `cargo clippy --workspace --all-targets --locked -- -D warnings` and `pnpm --dir web lint`.
- Test: `cargo test --workspace --locked <filter>` with the database running, where the filter is the affected
  module or test; drop it for shared code. `pnpm --dir web verify` checks the web app's format, lint, types and
  build.
- After changing an API route or type, run `just openapi` and commit the regenerated `openapi.json` and
  `schema.d.ts`; a test and CI reject stale ones.
- `just check` runs everything CI runs.

CI's `Required checks` runs all of them on changes outside Markdown and `docs/`, and a whitespace check on docs.

## Principles

- Business rules live in Rust types and run on the server. Route handlers, the MCP server and the web app are
  thin adapters over the same operations; the web app displays costs, prices and stock, it never computes them.
- Model invariants in types and validate external input at its boundary. Money and quantities use `Decimal`,
  never floating point.
- A quantity carries its unit in its type, never in a name (`duration`, not `duration_ms`). Store it exactly, in
  the smallest unit of its dimension, so converting an input only multiplies. Store a ratio with the smallest
  numerator unit over the largest denominator unit (€/kg, €/h, €/kWh). Round only for display.
- Run every multi-step change in one database transaction. Keep SQLx inside `acebau-database`; only `acebau-api`
  knows HTTP. Ask before editing a migration that is already on `main`; add a new one instead.
- Never lose data implicitly: no destructive migration, startup step or command without explicit intent.

### Rust conventions in this repository

- Use free functions only where a framework requires them (`main`, Axum handlers) and in tests. Put behavior on
  the type that owns the data, a trait or an extension trait.
- Name variables for the values they hold. Group related statements; use blank lines around control flow, after
  `let` groups and before return expressions, except when the expression stands alone.
- Within a file: constants, errors, types, traits, implementations, then handlers. Keep each type's impls under
  it. Prefer a widely used crate over hand-written boilerplate.

### Web conventions in this repository

- The interface is in French. API types come only from the generated `schema.d.ts`; never write them by hand.

## Pull requests

- Work in a worktree under `.worktrees/` on `<type>/<issue>-<slug>`, where the type is one of the
  [PR templates](.github/PULL_REQUEST_TEMPLATE/): `feature`, `fix`, `docs` or `chore`.
- The maintainer squash-merges. Merging `main` dismisses an approval, so merge it only to resolve a conflict.
- The Rust CI jobs take several minutes; wait for `Required checks` instead of pushing again.
- On a Dependabot PR, comment `@dependabot rebase` for a conflict and leave anything else to the maintainer.
- Once no build or test is running, run `cargo clean` in your own worktree only.
- Propose a new rule here or in [REVIEW.md](REVIEW.md) only when the same feedback repeats on two PRs and can be
  spotted from a diff; the maintainer approves it. Remove rules that no longer catch anything.
