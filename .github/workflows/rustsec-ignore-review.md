---
name: RustSec ignore review
description: Reviews the ignored and tracked RustSec advisories weekly and proposes the fix that now resolves one.
on:
  schedule: weekly
  workflow_dispatch:
permissions:
  contents: read
  issues: read
  pull-requests: read
imports:
  - shared/rustsec.md
concurrency:
  group: rustsec
  queue: max
jobs:
  scan:
    if: ${{ !cancelled() && github.ref == 'refs/heads/main' }}
    runs-on: ubuntu-24.04
    timeout-minutes: 20
    permissions:
      contents: read
      issues: read
    outputs:
      needs_agent: ${{ steps.scan.outputs.needs_agent }}
    steps:
      - uses: actions/checkout@v7.0.1
        with:
          persist-credentials: false
      - uses: taiki-e/install-action@v2
        with:
          tool: cargo-deny@0.18.9
      - name: Install the pinned Rust toolchain
        run: rustup toolchain install
      - name: Test the scan helper
        run: python3 -m unittest discover -s .github/scripts
      - name: Scan the dependencies
        id: scan
        env:
          GH_TOKEN: ${{ github.token }}
        run: python3 -I .github/scripts/rustsec.py review
      - uses: actions/upload-artifact@v7.0.2
        if: steps.scan.outputs.needs_agent == 'true'
        with:
          name: rustsec-scan
          path: ${{ runner.temp }}/rustsec/report.json
          if-no-files-found: error
          retention-days: 7
safe-outputs:
  create-pull-request:
    title-prefix: "fix: "
    labels: [rustsec]
    draft: false
    fallback-as-issue: false
    max: 1
    allowed-files: [Cargo.lock, Cargo.toml, "crates/*/Cargo.toml", deny.toml]
---

# RustSec ignore review

The weekly review found advisories that `deny.toml` ignores or an open `rustsec` issue tracks, and that now need a
change: they are the `candidate_ids` of `/tmp/gh-aw/agent/rustsec-scan/report.json`. A candidate is `obsolete` when
the workspace is no longer affected, `fixable` when its `fix` command resolves it, or `upgradable` when patched
versions exist outside the current manifest requirement.

Propose one pull request, following the rules below, that resolves the candidates and, for each ignored one,
removes its entry from the `ignore` list of `deny.toml`, keeping every other line, comment and setting. A removed
ignore is part of the change, so name its ID in the title. When the fix fails a check, leave that advisory, and open
an issue for it only when no open one tracks it yet.
