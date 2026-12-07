# Web app

These rules apply to the SvelteKit app and add to the [repository-wide rules](../AGENTS.md).

## Commands

Run them from the repository root, or drop `--dir web` inside `web/`.

- Develop: `pnpm --dir web dev` serves the app on `localhost:5173` and proxies `/api` to the API.
- Format: `pnpm --dir web format`
- Lint: `pnpm --dir web lint`
- Check everything CI checks (format, lint, types, build, and client types matching the OpenAPI document):
  `pnpm --dir web verify`

## Conventions

- The interface is in French.
- API types come only from the generated `src/lib/api/schema.d.ts`; never write them by hand. Call the API through
  the typed client in `src/lib/api/client.ts`.
- Show a failed request from its error `code`, never from the HTTP status alone.
