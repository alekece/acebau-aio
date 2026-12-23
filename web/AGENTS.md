# Web app

These rules apply to the SvelteKit app and add to the [repository-wide rules](../AGENTS.md).

## Commands

Run them from the repository root, or drop `--dir web` inside `web/`.

- Develop: `pnpm --dir web dev` serves the app on `localhost:5173` and proxies `/api` to the API.
- Format: `pnpm --dir web format`
- Lint: `pnpm --dir web lint`
- Check everything CI checks: `pnpm --dir web verify`

## Match the approved screen

Before changing a screen, open the relevant [reference states](../docs/screens/README.md) and read the issue
and later decisions. Record the affected defaults, actions, navigation and return state in the issue if missing.
Name any agreed differences. If a referenced design is unavailable, recover it or ask about the missing decision
before guessing. For screens without a mockup, use the agreed specification and shared UI conventions.

Exercise the same path in the running app with the [verification skill](../.agents/skills/verify/SKILL.md).
An API limitation is a gap to address or raise with the maintainer before changing a promised interaction.

## Conventions

- Build interfaces from shadcn-svelte components (`pnpm dlx shadcn-svelte@latest add <component>`). Compose them
  into shared components such as `ActionButton` or `QuantityInput`; never rebuild a control from plain HTML.
- The shadcn components in `src/lib/components/ui` are the project's copies and carry its options, variants and
  translations: an optional detail, such as a hint, becomes a prop of the copy rather than a new component. To update
  one, add it again with `--overwrite`, then restore the project's changes that `git diff` shows as lost.
- Every color comes from the theme tokens in `src/routes/layout.css`, in light and dark: never a Tailwind palette
  class (`bg-emerald-600`) or a literal color, shadcn components included. A new meaning, such as a new state, gets a
  new token; a new look gets a new variant on the component. `pnpm --dir web check:colors` rejects literal colors.
- Visible interface text has matching French and English messages in `messages/fr.json` and `messages/en.json`.
- API types come only from the generated `src/lib/api/schema.d.ts`; never write them by hand. Call the API through
  the typed client in `src/lib/api/client.ts`.
- Show a failed request from its error `code`, never from the HTTP status alone.
