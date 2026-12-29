# Comptabilité

## Sub-features

- Overview and invoices — open the invoices behind the collections for the selected period.
- Receipts book — inspect the export and return to the same selection.

## How to get to it (user POV)

Open Comptabilité (`/accounting`), follow Voir les factures and choose Exporter le livre des recettes
from Autres actions.

## Driving it with Playwright

Preconditions: the seeded workshop has no collections or invoices.

Run `.agents/skills/verify/run.mjs accounting`.

- Check for Aucun encaissement and follow Voir les factures.
- Check that Factures is selected and shows 0 factures.
- Open the export and check that Exporter en Excel is disabled. Cancel and go back.
- Check that Voir les factures has focus again.

## Gotchas

An empty invoice list can result from a filter. The export covers collections in its own period.
For populated periods, use the [overview](../../../../web/tests/overview.test.ts) and
[invoice](../../../../web/tests/invoices.test.ts) tests.
