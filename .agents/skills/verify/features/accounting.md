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
  and Aucun encaissement is visible.

## Gotchas

Both pages use the same empty message. Check the selected tab to prove navigation.
For amounts and populated periods, use [the overview tests](../../../../web/tests/overview.test.ts).
