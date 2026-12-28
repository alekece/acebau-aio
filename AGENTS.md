# Acebau

Back office of the Acebau design brand. A Rust REST API over PostgreSQL serves a Svelte app, and an MCP server
lets AI assistants use the same operations. Product scope lives in the [specification](docs/SPECIFICATION.md),
technical decisions in the [architecture](docs/ARCHITECTURE.md).

Make the smallest change that fully solves the problem without sacrificing readability or useful tests. Follow
existing abstractions; don't introduce speculative ones. A clear issue needs no separate brainstorming, design or
plan approval: ask only when a missing decision would change the outcome. Screens are the exception: agree a
screen's section of the specification with the maintainer before building it. For screen work, carry the
[approved reference](docs/screens/README.md) and later decisions from the issue through implementation and review.
Give delegated implementers and reviewers the same links and interaction to check.

This file holds the rules shared by the whole repository. [`crates/AGENTS.md`](crates/AGENTS.md) adds the Rust
commands and conventions, and [`web/AGENTS.md`](web/AGENTS.md) those of the web app.

## Commands

- The tests and the API need PostgreSQL: `docker compose up -d --wait database`. The API reads its settings from
  `config.toml`, a copy of `config.example.toml`.
- After changing an API route or type, run `pnpm --dir web openapi` and commit the regenerated `openapi.json` and
  `schema.d.ts`; a test and CI reject stale ones.

## Principles

- Business rules run on the server. Route handlers, the MCP server and the web app are thin adapters over the same
  operations. The web app computes no costs, prices or stock except to display public TTC prices from HT and
  the global VAT rate using decimal arithmetic.
- Numbers are exact: money and quantities never use floating point, and are rounded only for display.
- Never lose data implicitly: no destructive migration, startup step or command without explicit intent.
- What links to an item never blocks its deletion: its parts are deleted with it, and what needs it is deleted too
  and what only uses it loses the value, unless they move to one replacement; records keep their own copy.
- Weigh each edge case by its likelihood and what it breaks. Handle the nominal path and the errors it can meet;
  for unlikely situations, such as edits from two tabs at once, guard only what could corrupt stored data and
  accept a display that catches up later.
- Name and model each concept in its own terms. Before introducing an abstraction, identify the current rule
  it expresses. Check that its names, behavior and documentation still make sense if a different feature
  uses it. Keep details specific to a caller with that caller.
- When implementing, simplifying, refactoring or reviewing a change, trace one plausible next change. Identify
  who owns the decision that would change, what callers can still rely on and which test would catch a
  regression. If one decision requires edits in several places, bring the rule back to its owner. Leave
  speculative extensions unbuilt.
- Use fictional names and data in tests and examples, including those in documentation, issues and pull requests.
  Use the real name when identifying a supported format.
- [The architecture](docs/ARCHITECTURE.md) records decisions, not code: change it only when a decision changes, and
  describe the decision rather than the types or signatures that implement it, which doc comments carry. Otherwise
  it changes with every refactor and trails the code.
- [The specification](docs/SPECIFICATION.md) records what each screen holds, its business rules and the interface
  conventions every screen shares, not where one screen places its controls. Once a screen is built, a change to
  it leaves the specification alone unless one of its sentences becomes false, which it then removes.
- Documentation describes the contract a caller relies on, in the domain's terms: what an item is or returns, and
  each error with when it happens. It stays true while the implementation changes, so it leaves out how the item
  works, what the code already says, where it is used and why it was written; the issue and the review belong in
  the PR.
- The maintainer's latest decision, an issue or the code win over a design document that disagrees with them: flag
  the stale document instead of following it, and fix a stale sentence by removing it rather than rewriting it.

## Pull requests

Follow [the delivery workflow](WORKFLOW.md) through verification, independent review, approvals and release.

- Work in a worktree under `.worktrees/` on `<type>/<issue>-<slug>`, where the type is one of the
  [PR templates](.github/PULL_REQUEST_TEMPLATE/): `feature`, `fix`, `docs` or `chore`.
- Title a PR as a conventional commit, such as `feat: add the machines screen`, with the type `feat`, `fix`,
  `docs`, `chore` or `refactor`. The squash merge makes the title the commit on `main`, from which the changelog
  is generated. Issue titles are plain sentences.
- [The approval policy](.github/approvals.yml) decides which pull requests merge without the maintainer; the
  maintainer squash-merges the others. Merging `main` into a branch dismisses an approval, so do it only to resolve
  a conflict.
- The Rust CI jobs take several minutes; wait for `Required checks` instead of pushing again.
- On a Dependabot PR, comment `@dependabot rebase` for a conflict and leave anything else to the maintainer.
- Propose a new rule in an `AGENTS.md` or in [REVIEW.md](REVIEW.md) only when the same feedback repeats on two PRs
  and can be spotted from a diff; the maintainer approves it. Remove rules that no longer catch anything.
