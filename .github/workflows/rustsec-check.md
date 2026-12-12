---
name: RustSec check
description: Scans the dependencies daily for RustSec advisories and proposes a fix, or the options, for each new one.
on:
  schedule:
    - cron: "0 18 * * *"
      timezone: Europe/Paris
  workflow_dispatch:
permissions:
  contents: read
  issues: read
  pull-requests: read
imports:
  - uses: shared/rustsec.md
    with:
      mode: check
      allowed-files: [Cargo.lock, Cargo.toml, "crates/*/Cargo.toml"]
concurrency:
  group: rustsec
  queue: max
---

# RustSec check

The daily scan found advisories that no open `rustsec` issue or pull request tracks: the `candidate_ids` of the
report, with the `packages` each affects. Propose one pull request that resolves as many of them as one verified
change can, then open an issue for each one it leaves. Leave `deny.toml` unchanged.
