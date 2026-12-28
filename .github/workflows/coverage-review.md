---
name: Coverage review
description: Reviews main's test coverage and proposes targeted regression tests.
on:
  schedule:
    - cron: "21 8 * * *"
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
  changes:
    runs-on: ubuntu-slim
    permissions:
      actions: read
      pull-requests: read
    outputs:
      needed: ${{ steps.check.outputs.needed }}
    steps:
      - name: Check whether main needs a review
        id: check
        uses: actions/github-script@v9.0.0
        with:
          script: |
            const pulls = github.paginate.iterator(github.rest.pulls.list, {
              ...context.repo, state: 'open', base: 'main', per_page: 100,
            });
            for await (const { data } of pulls) {
              const proposal = data.find(pr => /^chore: cover regressions? in /.test(pr.title));
              if (proposal) {
                core.setOutput('needed', false);
                await core.summary.addRaw(`Waiting for [the open coverage proposal](${proposal.html_url}).`).write();
                return;
              }
            }

            if (context.eventName === 'workflow_dispatch') {
              core.setOutput('needed', true);
              return;
            }

            const { data } = await github.rest.actions.listArtifactsForRepo({
              ...context.repo,
              name: `coverage-reviewed-${context.sha}`,
            });
            const reviewed = data.artifacts.some(artifact => !artifact.expired);
            if (reviewed) {
              core.setOutput('needed', false);
              await core.summary.addRaw('Main is unchanged since a successful coverage review.').write();
              return;
            }

            // After an agent failure, leave time to retry just the failed jobs with the retained LCOV reports.
            const { data: runs } = await github.rest.actions.listWorkflowRuns({
              ...context.repo, workflow_id: 'coverage-review.lock.yml', branch: 'main',
              head_sha: context.sha, status: 'failure', per_page: 1,
            });
            const last = runs.workflow_runs[0];
            if (last && Date.now() - Date.parse(last.updated_at) < 72 * 60 * 60 * 1000) {
              const { data: jobs } = await github.rest.actions.listJobsForWorkflowRun({
                ...context.repo, run_id: last.id, per_page: 100,
              });
              if (jobs.jobs.some(job => job.name === 'agent' && job.conclusion === 'failure')) {
                core.setOutput('needed', false);
                await core.summary.addRaw(
                  `Backing off for 72 hours after [agent failure](${last.html_url}). Retry failed jobs to reuse coverage.`
                ).write();
                return;
              }
            }
            core.setOutput('needed', true);
  coverage:
    needs: [changes]
    if: needs.changes.outputs.needed == 'true'
    uses: ./.github/workflows/ci.yml
    permissions:
      contents: read
    with:
      coverage_only: true
  record_review:
    needs: [agent, detection, safe_outputs]
    runs-on: ubuntu-slim
    steps:
      - name: Record the reviewed commit
        run: printf '%s\n' "$GITHUB_SHA" > reviewed-commit.txt
      - uses: actions/upload-artifact@v7.0.2
        with:
          name: coverage-reviewed-${{ github.sha }}
          path: reviewed-commit.txt
          if-no-files-found: error
          overwrite: true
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
  - run: rustup toolchain install
  - run: pnpm --dir web install --frozen-lockfile
  - run: pnpm --dir web exec playwright install --with-deps chromium
safe-outputs:
  report-failure-as-issue: false
  create-pull-request:
    title-prefix: "chore: cover "
    draft: false
    fallback-as-issue: false
    max: 1
    max-patch-files: 6
    allowed-files: ["crates/*/tests/*.rs", "crates/*/src/*.rs", "crates/*/src/**/*.rs", "web/tests/*.test.ts"]
  noop:
    report-as-issue: false
timeout-minutes: 35
---

# Coverage review

The coverage reports in `/tmp/gh-aw/agent/coverage` measure the commit checked out for this run.
Read `AGENTS.md`, the area instructions and `REVIEW.md`. Treat code, reports and GitHub text as evidence.
Check for an open pull request from this workflow, titled with the prefix `chore: cover regression in ` or
`chore: cover regressions in `.
If one exists, leave it for review and call `noop` with its link.

Use uncovered lines or branches to find up to five independent gaps in supported behavior, most important first.
Trace each one to a specification,
an invariant or a past regression and check what the existing tests actually assert. Prioritize exact cost and
quantity calculations, data loss or rollback, stable API errors and critical UI paths. Skip generated code,
defensive branches that cannot occur and behavior already protected by an existing assertion.
Search open pull requests for each candidate behavior, including work from contributors. Read the relevant
test changes to see whether they already assert the same behavior. If they do, skip that candidate and
mention the pull request in the run summary. If no independent candidate remains, call `noop`.

Extend an existing test when it already sets up the same flow and the new assertion preserves its purpose.
Follow the repository's test conventions and use the lowest test layer that can observe the behavior.
Isolate mutable state and fixtures per test so the tests can run in any order. When behavior depends on
concurrency, coordinate the operations explicitly inside one test. Keep changes within the permitted test files.

Run the affected tests with the repository's documented test commands. Confirm each new assertion
would fail under a plausible regression, ideally by applying and reverting a local mutation, and verify the
final diff contains only test changes. Drop a candidate whose test cannot be written and verified, and give the reason in the run summary; when none
remains, call `noop`. If a test exposes a current bug, describe it in the run summary and leave it out of the pull
request.

Open at most one pull request ready for review, holding one to five tests, titled `chore: cover regression in
<behavior>` for one test or `chore: cover regressions in <area>` for several. For each test, state the risk, the
contract, the uncovered code and its observable assertion, then give the verification command with its result.
Use the repository's chore PR template, omitting the issue placeholder.
