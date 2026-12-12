---
name: verify
description: >-
  Prove a change does what its issue asks by running it: the Rust tests for rules and API routes, and the running
  app driven by a headless Playwright script for anything a user sees or does. Use before committing, before opening
  or updating a PR, or when asked to verify a change.
---

# Verify a change

Run the change and observe the issue's expected result, then report the commands you ran and what they showed;
never report success without running them. Every change gets the same verification, and it must stay fast: reuse
what is already built and running rather than rebuilding.

## Choose the evidence

Read only the guides for guarantees the issue asks you to prove. Combine them when a scenario crosses boundaries.
Use the commands below and check that the filter actually ran the intended test.

- [Repository](references/repository.md) for reads, filters and writes
- [Transaction](references/transaction.md) for atomicity and rollback
- [Calculation](references/calculation.md) for exact quantities and ratios
- [API](references/api.md) for HTTP contracts
- [Storage](references/storage.md) for file contents and ownership
- [Browser](references/browser.md) for user interactions and delayed responses

## Rules, calculations and API routes

Run the affected tests with `cargo test --workspace --locked <filter>`, using `#[sqlx::test]` for anything that
touches the database. They need PostgreSQL (`docker compose up -d --wait database`) and its URL in
`DATABASE_URL`, as in [`crates/AGENTS.md`](../../../crates/AGENTS.md).

## What a user sees or does

1. Start the stack once: the database, `pnpm --dir web install`, the API with
   `cargo run --bin acebau-api -- --config config.toml serve` (copy `config.example.toml` to `config.toml` first if
   it is missing) and the web app with `pnpm --dir web dev`. The web app reloads on save; restart the API after
   each Rust or configuration change, which rebuilds incrementally in seconds. Never build the Docker image to
   verify a change. If another worktree holds a port, pick another with the API's `serve --port` flag, and Vite's
   `--port` with `API_URL` pointing at the API.
2. Drive the issue's scenario with a headless Playwright script against the web app, and check how the interface
   responds. Keep a scenario that covers lasting behavior as an end-to-end test.
3. Take a screenshot only when a step fails, or when the screen has a design to compare against.

Stop the processes you started when you are done.
