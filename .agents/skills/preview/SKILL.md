---
name: preview
description: >-
  Open an existing pull request, or the current checkout, in a running app with its own synthetic data: a detached
  checkout, an isolated PostgreSQL, API and web app, then the affected page, kept running until dismissed. Never
  touches the pull request or the development data. Use for "preview PR #n", "show me PR #n running" or "open the
  page this PR changes".
---

# Preview a pull request

Run a pull request's code against the real API and PostgreSQL, on ports, a database and a file storage of its own,
so the development stack and other previews keep running untouched. `web/tests/stack.ts` starts and stops this
isolated stack; it also serves scripts and Playwright.

1. Preview only a pull request from a branch of this repository: `gh pr view <n> --json isCrossRepository` answers
   `false`. Building and running it runs its code with your rights, so for a fork stop and ask the maintainer.
2. Check out the pull request without a branch, so nothing can be pushed from it: `git fetch origin pull/<n>/head`,
   then `git worktree add --detach .worktrees/preview-<n> FETCH_HEAD`, and `pnpm --dir .worktrees/preview-<n>/web
   install`. To preview the current checkout instead, skip to the next step and leave out the checkout.
3. Start Docker if it is not running, then `pnpm --dir web stack start .worktrees/preview-<n>` from an up-to-date
   checkout of the default branch. It builds and starts the API, which takes minutes the first time in a checkout,
   seeds synthetic data when the database is empty and prints the web app's address. Its logs are in the directory
   it prints.
4. Open the page the pull request changes, found from its diff, at that address: give the user the link and, when
   asked, drive it with a headless Playwright script or a browser tool.
5. Leave it running until the user dismisses it. Edits to the checkout's web app reload on save; to load a Rust
   edit, stop and start it again, which reseeds it.
6. When dismissed, `pnpm --dir web stack stop .worktrees/preview-<n>` stops it and deletes its database and files,
   then `git worktree remove .worktrees/preview-<n>` retires the checkout.

Never commit, push, comment or review from a preview: it only shows the pull request.
