# Comptabilité

## Sub-features

- Overview — inspect the empty receipts summary.
- Receipts — follow its link to the ledger.

## How to get to it (user POV)

Open Comptabilité (`/accounting`) and follow Voir le livre.

## Driving it with Playwright

Preconditions: the seeded workshop has no receipts.

Run `.agents/skills/verify/run.mjs accounting`.

- Overview — check for Aucun encaissement and activate the Voir le livre link.
- Receipts — the Livre des recettes tab is selected (`aria-selected="true"`)
  and the footer shows 0 recettes.

## Gotchas

Both pages use the same empty message. Check the selected tab to prove navigation.
On narrow screens the empty message can be outside the visible columns. Check the full count in the viewport.
For amounts and populated periods, use [the overview tests](../../../../web/tests/overview.test.ts).
