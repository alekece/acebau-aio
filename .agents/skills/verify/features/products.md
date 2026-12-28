# Produits

## Sub-features

- List — recognize the product link.
- Detail — inspect its current version and return to the list.

## How to get to it (user POV)

Open Produits (`/products`), then Lampe Littoral Lampe Galet.

## Driving it with Playwright

Preconditions: the disposable workshop has Lampe Galet with a first version.
On a fresh verification stack only, run `.agents/skills/verify/run.mjs seed-product`.
It creates v1 in Atelier through the API if missing and reads the product back.

Run `.agents/skills/verify/run.mjs products`.

- List — the Lampe Galet link appears. Open it and check the product URL and heading.
- Detail — the Version combobox shows v1. Go Back and check that the link reappears.

## Gotchas

The [demo seed](../../../../web/tests/seed.ts) creates a product without a version.
With that data the breadcrumb alone can appear. A heading and version are both required.
Keep the unmodified seed when investigating the no-version case.
