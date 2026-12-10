# Web app

These rules apply to the SvelteKit app and add to the [repository-wide rules](../AGENTS.md).

## Commands

Run them from the repository root, or drop `--dir web` inside `web/`.

- Develop: `pnpm --dir web dev` serves the app on `localhost:5173` and proxies `/api` to the API.
- Format: `pnpm --dir web format`
- Lint: `pnpm --dir web lint`
- Check everything CI checks (format, lint, literal colors, types, build, end-to-end tests, and client types
  matching the OpenAPI document): `pnpm --dir web verify`

## Conventions

- Build interfaces from shadcn-svelte components (`pnpm dlx shadcn-svelte@latest add <component>`). Compose them
  into shared components such as `ActionButton` or `QuantityInput`; never rebuild a control from plain HTML.
- Every color comes from the theme tokens in `src/routes/layout.css`, in light and dark: never a Tailwind palette
  class (`bg-emerald-600`) or a literal color, shadcn components included. A new meaning, such as a new state, gets a
  new token; a new look gets a new variant on the component. `pnpm --dir web check:colors` rejects literal colors.
- Visible interface text has matching French and English messages in `messages/fr.json` and `messages/en.json`.
- API types come only from the generated `src/lib/api/schema.d.ts`; never write them by hand. Call the API through
  the typed client in `src/lib/api/client.ts`.
- Show a failed request from its error `code`, never from the HTTP status alone.
