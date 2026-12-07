---
name: verify
description: >-
  Prove a change does what its issue asks with the cheapest convincing evidence: a Rust test for rules and API
  behavior, the running app only for what the user sees or does. Use before opening or updating a PR, or when
  asked to verify, try it in the app, or capture evidence.
---

# Verify a change

The issue's verification scenario and expected result define done. Use the first level below that proves them, then
report the steps you ran and what you saw; never report success without them.

## 1. Rules and API behavior: a Rust test

For calculations, validation, persistence or a route's response, write the scenario as a test and run
`cargo test --workspace --locked <test-name>` with the database running (`docker compose up -d --wait database`).
Use `#[sqlx::test]` for anything that touches the database: it gives each test its own fresh database. Send
requests to the router with `tower::ServiceExt::oneshot`, as the existing API tests do. The passing test is the
evidence; don't open the app too.

## 2. What the user sees or does: the running app

Only for screens, forms and interactions. Exercise the scenario and the nearby behavior it could break, nothing
more.

- Run `cargo run --bin acebau-api -- serve` and `pnpm --dir web dev` in the background, then open
  <http://localhost:5173> in the browser tool.
- To check the production build instead, run `docker compose -p <worktree-folder> up --build -d`, open
  <http://localhost:8080>, then stop it with `docker compose -p <worktree-folder> down`.

## Evidence

- One screenshot for a static change, at desktop width and, when the layout changes, at mobile width. A clip only
  when motion or interaction is the point: five to ten frames named `frame-001.png`, … joined with
  `convert -delay 30 -loop 0 frame-*.png clip.gif`.
- Save evidence under `.playwright-mcp/`, which Git ignores. Caption it in the PR with what it shows and the commit.

## Gotchas

- Every worktree's database uses port 5432. If another worktree's database holds it, stop that one only if it is
  yours and idle; otherwise say the app could not run.
- Uploading images to a PR needs the maintainer's own GitHub login; app tokens are rejected.
