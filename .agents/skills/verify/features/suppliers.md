# Fournisseurs

## Sub-features

- Search — narrow the supplier list by name.
- Detail — open the selected supplier with the keyboard and read its email.

## How to get to it (user POV)

Open Composants → Fournisseurs (`/components?tab=suppliers`) and search for Martin.

## Driving it with Playwright

Preconditions: the seeded workshop has Cartonnerie du Port and Plastiques Martin.

Run `.agents/skills/verify/run.mjs suppliers`.

- Search — check the Cartonnerie du Port link first. Fill the searchbox with Martin.
  That link disappears and Plastiques Martin remains.
- Detail — press Enter on the matching link. Check the supplier URL, the Plastiques Martin heading
  and `contact@example.com` in `#supplier-email`.

## Gotchas

The list loads asynchronously. Seeing no unrelated supplier before it loads proves nothing.
