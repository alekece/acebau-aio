---
name: RustSec check
description: Scans the dependencies daily for RustSec advisories and proposes a fix, or the options, for each new one.
on:
  schedule: daily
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
        run: python3 -I .github/scripts/rustsec.py check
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
    allowed-files: [Cargo.lock, Cargo.toml, "crates/*/Cargo.toml"]
---

# RustSec check

The daily scan found RustSec advisories that no open issue or pull request with the `rustsec` label tracks: they
are the `candidate_ids` of `/tmp/gh-aw/agent/rustsec-scan/report.json`, with the affected `packages`, the
`upgrade_targets` and, when a targeted update resolves the advisory, the `fix` command that does.

Propose one pull request that resolves as many candidates as one verified change can, following the rules below.
Then open an issue for each candidate it leaves, unless it resolves none and nothing changed since a closed issue.
