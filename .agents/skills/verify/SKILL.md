---
name: verify
description: >-
  Prove a change does what its issue asks with the cheapest convincing evidence, in proportion to the change. Use
  before opening or updating a PR, or when asked to verify a change.
---

# Verify a change

Pick the cheapest evidence that shows the issue's expected result, run it, and report the command and what it
showed. Stop as soon as the result is shown; never report success without running something.

- **Rules, calculations and API routes:** a Rust test, with `#[sqlx::test]` when it touches the database.
- **Screens:** a headless Playwright test that performs the interaction and checks how the interface responds. For
  a small change, such as a new button, checking that it is there and responds is enough.
- **Screenshots:** only when the screen has a design to compare against. Never click through the app by hand.

The Rust tests need PostgreSQL: `docker compose up -d --wait database`.
