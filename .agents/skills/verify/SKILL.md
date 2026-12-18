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
   responds. Keep a scenario that covers lasting behavior as an end-to-end test: on the pull request, the evidence
   workflow runs the end-to-end tests it changes and records their screenshots, videos and traces as an artifact
   for that commit.
3. Take a screenshot locally only to understand a failing step.

Stop the processes you started when you are done.

## Evidence in the pull request

For a feature or a fix, the description's Verification section summarizes in text what you verified and what you saw,
names the revision you tested, and lists what you could not verify. For a visual or interaction change, it links the
evidence artifact recorded for that revision, found in the evidence run's summary; it shows the state after the change,
and describes the state before in words. For a calculation, it gives the business examples you measured as text, with no
artifact. After each push, update the revision and the link, or mark the evidence as stale.
