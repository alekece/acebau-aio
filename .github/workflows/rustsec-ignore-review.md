---
name: RustSec ignore review
description: Reviews the ignored and tracked RustSec advisories weekly and proposes the fix that now resolves one.
on:
  schedule:
    - cron: "45 8 * * 6"
      timezone: Europe/Paris
  workflow_dispatch:
permissions:
  contents: read
  issues: read
  pull-requests: read
imports:
  - uses: shared/rustsec.md
    with:
      mode: review
      allowed-files: [Cargo.lock, Cargo.toml, "crates/*/Cargo.toml", deny.toml]
concurrency:
  group: rustsec
  queue: max
---

# RustSec ignore review

The weekly review lists in the report's `candidate_ids` the advisories that `deny.toml` ignores, with the status
`ignored`, or no longer needs to, `obsolete`, and those only an open issue tracks, `affected`. Propose one pull
request that removes each obsolete ignore and resolves as many of the others as one verified change can, removing
their ignores too. Keep every other line of `deny.toml`. When nothing resolves an advisory, keep its ignore.
