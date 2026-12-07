# Acebau

Back office of the Acebau design brand. A Rust REST API over PostgreSQL serves a Svelte app, and an MCP server
will let AI assistants use the same operations. Product scope lives in the [specification](docs/SPECIFICATION.md),
technical decisions in the [architecture](docs/ARCHITECTURE.md).

Make the smallest change that fully solves the problem without sacrificing readability or useful tests. Follow
existing abstractions; don't introduce speculative ones. A clear issue needs no separate brainstorming, design or
plan approval: ask only when a missing decision would change the outcome. Screens are the exception: agree a
screen's section of the specification with the maintainer before building it.

This file holds the rules shared by the whole repository. [`crates/AGENTS.md`](crates/AGENTS.md) adds the Rust
commands and conventions, and [`web/AGENTS.md`](web/AGENTS.md) those of the web app.

## Commands

- The tests and the API need PostgreSQL: `docker compose up -d --wait database`. The API reads its settings from
  `config.toml`, a copy of `config.example.toml`.
- After changing an API route or type, run `pnpm --dir web openapi` and commit the regenerated `openapi.json` and
  `schema.d.ts`; a test and CI reject stale ones.

CI's `Required checks` runs the Rust and web checks on changes outside Markdown and `docs/`, and a whitespace check
on docs.

## Principles

- Business rules run on the server. Route handlers, the MCP server and the web app are thin adapters over the same
  operations; the web app displays costs, prices and stock, it never computes them.
- Numbers are exact: money and quantities never use floating point, and are rounded only for display.
- Never lose data implicitly: no destructive migration, startup step or command without explicit intent.

## Pull requests

- Work in a worktree under `.worktrees/` on `<type>/<issue>-<slug>`, where the type is one of the
  [PR templates](.github/PULL_REQUEST_TEMPLATE/): `feature`, `fix`, `docs` or `chore`.
- Title a PR as a conventional commit, such as `feat: add the machines screen`, with the type `feat`, `fix`,
  `docs`, `chore` or `refactor`. The squash merge makes the title the commit on `main`, from which the changelog
  is generated. Issue titles are plain sentences.
- A pull request is ready once the `code-review` skill reviewed its latest commit with no finding left, its checks
  pass and every thread is resolved. Then run the `approvals` skill on it, which reads
  [the approval policy](.claude/approvals.yml) from `main`:
  - when the policy needs no person, merge the reviewed commit with
    `gh pr merge --squash --auto --match-head-commit <reviewed sha>`, which waits for the required checks;
  - otherwise, add the `needs-attention` label and comment what the maintainer needs to decide or check. The
    maintainer squash-merges it.

  Disable auto-merge (`gh pr merge --disable-auto`) before pushing again. Merging `main` into a branch dismisses an
  approval, so do it only to resolve a conflict.
- The Rust CI jobs take several minutes; wait for `Required checks` instead of pushing again.
- On a Dependabot PR, comment `@dependabot rebase` for a conflict and leave anything else to the maintainer.
- Propose a new rule in an `AGENTS.md` or in [REVIEW.md](REVIEW.md) only when the same feedback repeats on two PRs
  and can be spotted from a diff; the maintainer approves it. Remove rules that no longer catch anything.
