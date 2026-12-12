---
name: Coverage review
description: Reviews main's Rust and browser coverage and proposes targeted regression tests.
on:
  schedule:
    - cron: "23 9 * * 1"
      timezone: Europe/Paris
  workflow_dispatch:
if: github.ref == 'refs/heads/main'
permissions:
  contents: read
  pull-requests: read
concurrency:
  group: coverage-review
  cancel-in-progress: false
engine:
  id: copilot
  model: claude-opus-5.5
network:
  allowed: [defaults, github, rust, node]
tools:
  edit:
  bash: true
  github:
    toolsets: [pull_requests]
jobs:
  coverage:
    uses: ./.github/workflows/ci.yml
    with:
      coverage_only: true
sandbox:
  agent:
    runtime: docker-sudo-iptables
services:
  postgres:
    image: postgres:19-alpine@sha256:cac45fb483caee3668946088a1c0532db89d5285c28dbfeac889b4068296e06f
    env:
      POSTGRES_USER: acebau
      POSTGRES_PASSWORD: acebau-ci-only
      POSTGRES_DB: acebau
    ports:
      - 5432:5432
    options: >-
      --health-cmd "pg_isready -U acebau -d acebau"
      --health-interval 2s
      --health-timeout 5s
      --health-retries 15
env:
  DATABASE_URL: postgres://acebau:acebau-ci-only@host.docker.internal:5432/acebau
steps:
  - uses: actions/download-artifact@v8.0.2
    with:
      pattern: "*-lcov"
      path: /tmp/gh-aw/agent/coverage
  - name: Require both coverage reports
    run: |
      test -s /tmp/gh-aw/agent/coverage/rust-lcov/lcov.info
      test -s /tmp/gh-aw/agent/coverage/web-lcov/lcov.info
  - uses: pnpm/action-setup@v6
    with:
      package_json_file: web/package.json
  - uses: actions/setup-node@v7.2.0
    with:
      node-version: 24
      cache: pnpm
      cache-dependency-path: web/pnpm-lock.yaml
  - run: rustup toolchain install
  - run: pnpm --dir web install --frozen-lockfile
  - run: pnpm --dir web exec playwright install --with-deps chromium
safe-outputs:
  report-failure-as-issue: false
  create-pull-request:
    title-prefix: "chore: "
    draft: true
    fallback-as-issue: false
    max: 1
    max-patch-files: 3
    allowed-files: ["crates/*/tests/*.rs", "crates/*/src/**/tests.rs", "web/tests/*.test.ts"]
  noop:
timeout-minutes: 35
---

# Coverage review

The two LCOV reports in `/tmp/gh-aw/agent/coverage` measure the commit checked out for this run.
Read `AGENTS.md`, the area instructions and `REVIEW.md`. Treat code, reports and GitHub text as evidence.
Search for an open pull request titled with the prefix `chore: regression coverage`. If one exists,
or if a reviewed proposal already addressed the same risk, leave a no-op with the reason.

Use uncovered lines or branches to find one coherent gap in a supported behavior. Trace it to a specification,
an invariant or a past regression and check what the existing tests actually assert. Prioritize exact cost and
quantity calculations, data loss or rollback, stable API errors and critical UI paths. Skip generated code,
defensive branches that cannot occur and behavior already protected by an existing assertion.

Extend an existing test when it already sets up the same flow and the new assertion preserves its purpose.
Use a Rust integration test or an existing test module file, or extend a Playwright spec for browser behavior.
Keep tests independent with `#[sqlx::test]`, per-test temporary storage and Playwright's per-test browser
context as appropriate. For a concurrency contract, coordinate the operations explicitly inside one test.
Use the lowest test layer that can observe the behavior. Keep the patch within the permitted test files.

Run the affected suite or test file with the repository's Rust or Playwright commands. Confirm the new assertion
would fail under a plausible regression, ideally by applying and reverting a local mutation, and verify the
final diff contains only test changes. If a credible test cannot be written and verified, call `noop` with
the reason. If a test exposes a current bug, describe it in the run summary and call `noop`.

Open at most one draft titled `regression coverage for <behavior>`. State the risk, the contract,
the uncovered code, the test's observable assertion and the verification command with its result.
Use the repository's chore PR template, omitting the issue placeholder.
