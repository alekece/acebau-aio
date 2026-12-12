---
description: Audits the agent instructions weekly with Anthropic's prompt audit and keeps one pull request of fixes.
on:
  schedule:
    - cron: "0 7 * * 1"
      timezone: Europe/Paris
  workflow_dispatch:
permissions:
  contents: read
  pull-requests: read
engine:
  id: copilot
  model: claude-opus-5.5
skills:
  - anthropics/skills/skills/claude-api@
tools:
  edit:
  bash: true
  github:
    toolsets: [pull_requests]
checkout:
  fetch: ["*"]
  fetch-depth: 0
steps:
  - name: Check out the open audit pull request
    env:
      GH_TOKEN: ${{ github.token }}
    run: |
      mkdir -p /tmp/gh-aw/agent
      pr=$(gh pr list --repo "$GITHUB_REPOSITORY" --label prompt-audit --state open --json number,headRefName \
        --jq '.[0] // empty | "\(.number) \(.headRefName)"')

      if [ -n "$pr" ]; then
        read -r number branch <<< "$pr"
        git checkout -B "$branch" "origin/$branch"
        echo "Open audit pull request: #$number on $branch" > /tmp/gh-aw/agent/prompt-audit-pr.txt
      else
        echo "No open audit pull request" > /tmp/gh-aw/agent/prompt-audit-pr.txt
      fi
safe-outputs:
  create-pull-request:
    title-prefix: "docs: "
    labels: [prompt-audit]
    draft: false
    allowed-files: [AGENTS.md, "**/AGENTS.md", REVIEW.md, ".agents/skills/**"]
    protected-files:
      exclude: [AGENTS.md, .agents/]
  push-to-pull-request-branch:
    target: "*"
    required-labels: [prompt-audit]
    allowed-files: [AGENTS.md, "**/AGENTS.md", REVIEW.md, ".agents/skills/**"]
    protected-files:
      exclude: [AGENTS.md, .agents/]
  update-pull-request:
    target: "*"
    title: false
  noop:
timeout-minutes: 30
---

# Prompt audit

Run the prompt audit from the `claude-api` skill (`shared/prompt-audit.md`) on this repository's agent instructions:
`AGENTS.md`, `crates/AGENTS.md`, `web/AGENTS.md`, `REVIEW.md` and the skills under `.agents/skills/`. The `CLAUDE.md`
files only import `AGENTS.md`. Target the newest Claude models the skill documents.

Nobody answers questions during this run, so decide on your own. The pull request is the proposal the audit asks for:
the maintainer reads and merges it. Apply only the high-confidence findings as edits; list the others in the report.

`/tmp/gh-aw/agent/prompt-audit-pr.txt` says whether an audit pull request is already open. If one is, its branch is checked out:
audit the files as they are on it.

- **Nothing new to change:** call `noop`.
- **An audit pull request is open:** commit your new edits and push them with `push_to_pull_request_branch` to that
  pull request, then replace its description with `update_pull_request` so it covers all of its changes.
- **No audit pull request is open:** open one with `create_pull_request`, titled after what it changes.

Write the description from the repository's docs template (`.github/PULL_REQUEST_TEMPLATE/docs.md`), keeping its
headings and leaving `Closes #` out. Under "What changes", give the audit report: each finding with its `file:line`,
the pattern it matches, why it no longer fits, and whether it is applied. Keep it short and plain.
