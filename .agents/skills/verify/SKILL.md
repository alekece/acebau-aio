---
name: verify
description: >-
  Verify a specific Acebau change on request or as a delivery step. Exercise Rust rules and API routes
  with focused tests, or drive the real web app with Playwright and capture visual evidence.
---

# Verify a change

Start from the expected outcome and the action that could disprove it. Pick the relevant checks below.
Record what you ran, the result and any gaps. Reuse earlier evidence only if the relevant code, inputs
and environment still match.

## Rules, calculations and API routes

Run `cargo test --workspace --locked <filter>` and check that the intended tests actually ran.
Use `#[sqlx::test]` for database work. Start PostgreSQL with `docker compose up -d --wait database`
and set `DATABASE_URL` as in [the Rust instructions](../../../crates/AGENTS.md). Report measured
inputs and outputs for calculations. Check stored effects through a fresh read.

## Launch

For a web change, use a dedicated worktree with Docker, Rust, Node 24.6+ and pnpm. From its root:

1. Run `pnpm --dir web install --frozen-lockfile`. If Chromium is missing, run
   `pnpm --dir web exec playwright install chromium`.
2. Run `.agents/skills/verify/run.mjs preflight`. If the checkout already has a stack directory
   or Docker volume, use a fresh worktree. Leave development data and
   [previews](../preview/SKILL.md) alone.
3. Run `pnpm --dir web stack start`. It starts PostgreSQL, the API and Vite on checkout-specific
   ports with isolated storage and a [fictional workshop](../../../web/tests/seed.ts). No login is needed.
   Keep this instance for the session and drive it serially. Vite reloads web edits. Stop and start
   your stack after Rust or configuration edits and repeat the scenario setup.

## Doctor

Run `.agents/skills/verify/run.mjs doctor` before driving and after any surprise. Check the printed
checkout revision, URL and log directory. It checks both recorded processes, API health through Vite
and a read of the seeded workshop. The revision describes the checkout, not the running binary.
If stale or unhealthy, inspect the logs and restart only your own stack. Retry in a fresh browser context.

## Drive

Pick a [mapped journey](features/README.md) and follow its preconditions. For example:

```sh
PLAYWRIGHT_EVIDENCE=true .agents/skills/verify/run.mjs suppliers
```

This filters by Martin and opens the matching supplier with Enter in Chromium at 1440×900 and 390×844
in French. Each journey starts with a fresh browser context per size. They share the database.

If the journey misses the change, drive the actual path with Playwright against the printed URL.
Use roles and labels, observe the transition and check what survives Back or reload. Check defaults,
focus, hover, action order, empty, pending and error states where relevant. Confirm writes separately
through the API or stored files. Use real services except at existing external test boundaries.
Keep lasting regressions in [the browser tests](../../../web/tests) and run the affected spec, e.g.
`PLAYWRIGHT_EVIDENCE=true pnpm --dir web exec playwright test tests/suppliers.test.ts`.

## Evidence

- The runner prints a unique temporary directory for PNGs and, with `PLAYWRIGHT_EVIDENCE=true`,
  a short WebM per width. Inspect them. For screen changes compare the [approved reference](../../../docs/screens/README.md)
  and the running app with matching data, locale and viewport. Check narrow layouts for readability and
  reachable actions. For before/after evidence repeat the same journey on both revisions in separate
  worktrees. Two successive screens on one revision show a transition only.
- In the PR's Verification section give the tested revision, action, result, baseline and gaps.
  Link the reference, state, viewport and matching proof. Cite the decision behind intentional differences.
  The [web CI jobs](../../../.github/workflows/ci.yml) record changed `web/tests/*.test.ts` specs
  during their normal run. Link the matching `evidence-<head SHA>-<shard>` artifacts from the job
  summaries. Attach any missing captures from local verification directly to the PR. After a push,
  refresh the evidence or mark it stale.

## Cleanup

Save proof outside the stack directory and copy any needed `web/test-results` before another test run.
Even on failure, stop only the stack you started with `pnpm --dir web stack stop` (deletes its database
and files). Check `pnpm --dir web stack status` and confirm the proof still opens. Stop any other services
you started for verification. Keep a requested interactive preview separate.
