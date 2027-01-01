# Screen references

Use the approved mockup for layout and interaction, the [specification](../SPECIFICATION.md) for business rules
and shared conventions, and the maintainer’s latest decisions for changes to either. Link the relevant states
directly from the issue. If a disagreement would change what the owner sees or can do, resolve it before
building that part. An existing implementation alone does not establish approval.

For a new design, keep a versioned link accessible to implementers and reviewers, or add captures with fictional
data here. Include the steps between states. Keep the approved reference separate from screenshots of the app
under review. Update the reference only after the maintainer agrees to a change.

## Stock V8

The [approved Stock prototype](https://github.com/alekece/acebau-aio/issues/748) uses fictional data in French
at 1440 and 390 px wide. Some captures extend below the viewport. The V7 footer and inactive Production link
belong to the prototype. Use the [Stock rules](../SPECIFICATION.md#stock-screen) for calculations, including
which references trigger an alert.

| Screen | Reference states | Interaction to check |
| --- | --- | --- |
| [Vue d’ensemble](https://github.com/alekece/acebau-aio/issues/756) | [Desktop](stock-v8/overview.png) · [Narrow](stock-v8/overview-small.png) · [Seven days](stock-v8/idle.png) | Open Opérations → Stock. The four shortcuts open their lists without staying selected. The only global « Saisir un mouvement » sits below them. Keep both panels the same size as you page through results. Open a colour in « Filaments sans sortie » for the same period. Return and search the movements below. |
| À racheter | [Purchase breakdown](stock-v8/purchase.png) → [Receipt](stock-v8/receipt.png) | Open « 5 bobines » for PETG rapide · Transparent. Check the net need and projected availability. Close the breakdown and use the receipt icon. Check the prefilled 5 kg, enable costs per line and enter the lot cost. Only confirmation adds stock. |
| [Stock lists](https://github.com/alekece/acebau-aio/issues/751) | [Filaments](stock-v8/filaments.png) · [Composants](stock-v8/materials.png) · [Pièces imprimées](stock-v8/pieces.png) · [Produits finis](stock-v8/products.png) | Check the default columns. Filter a range or product. Expand it with the chevron or open its own list by name. Open a reference with Enter. Back restores the filtered list and expanded rows. |
| [Counting](https://github.com/alekece/acebau-aio/issues/750) | [Références à compter](stock-v8/uncounted.png) · [Count](stock-v8/count.png) | From the overview open the missing counts. Use the clipboard on Patère Dune · Lilas. The same dialog opens from Atelier with the quantity focused. Enter 3 or count zero, confirm and check that the reference leaves this list. |
| [Movements](https://github.com/alekece/acebau-aio/issues/752) | [Transfer](stock-v8/transfer.png) · [Reset](stock-v8/zero.png) · [Blocked reset](stock-v8/zero-blocked.png) | From a row, change « Motif » to withdraw, reserve or release stock. Add a second reference and check the preview. With two workshops, transfer 8 units of Vis M3 × 10 to the annex. Check both balances. In Filaments, try « Mettre à zéro » for Noir, cancel, then try Lilas with a reservation. |
| [Reference](https://github.com/alekece/acebau-aio/issues/755) | [Filament](stock-v8/filament.png) · [Narrow](stock-v8/filament-small.png) | Open Solène · PLA Meta · Noir. Edit « En stock » or « Emplacement » and leave the field. Change the period. Keep the summary above a single stock curve, without daily bars. Inspect a day with the pointer or arrow keys and compare the history below. |
| [Défauts](https://github.com/alekece/acebau-aio/issues/753) | [All defects](stock-v8/defects.png) → [Finished variant](stock-v8/product.png) → [Stock settings](stock-v8/settings.png) | Open « Produits avec défaut » or a product's defect count for just that product. Open Lampe Alba · Origine · Blé. Edit the description or severity inline. Use the gear to change a discount and return to the variant. Check the separate sale and removal confirmations. |
| [Atelier](https://github.com/alekece/acebau-aio/issues/754) | [Produits](stock-v8/catalogue-products.png) · [Composants → Matériaux](stock-v8/catalogue-components.png) | Keep the catalogue actions and navigation. « Disponible » starts visible and can be hidden. A dash offers « Compter » for just the missing references. Save or cancel in place without a stock side panel. |

### Decision since V8

The [one-spool alert](https://github.com/alekece/acebau-aio/issues/756#issuecomment-8285120411) supersedes
the sample alert counts, colours and rows in these captures. Check the same [replenishment rules](../SPECIFICATION.md#replenishment)
in the overview and lists. The 30-day breakdown explains the suggested purchase only.

## Finance

The desktop screens below take precedence over V19 for [invoices and collections](https://github.com/alekece/acebau-aio/issues/731),
[purchases](https://github.com/alekece/acebau-aio/issues/732), [banking](https://github.com/alekece/acebau-aio/issues/733)
and [monthly returns](https://github.com/alekece/acebau-aio/issues/734). These are reference states with fictional
data. The prototype simulates file recognition. An unrecognized document cannot establish an amount or a match.

| Screen | Reference states and interactions |
| --- | --- |
| Comptabilité | [Current month](finance/accueil.png) → [All years](finance/annees.png) → select a year, then a month. Open outstanding invoices and return to the same selection. |
| Factures | [List](finance/factures.png) → [Secondary actions](finance/actions.png) → [Enter an invoice](finance/saisie.png) or [Export receipts](finance/export.png). Open the [invoice](finance/facture.png), [collect payment](finance/encaissements.png) and return from the [paid invoice](finance/encaissee.png). |
| Achats | [List](finance/achats.png) → [TTC only](finance/ttc.png) → [Add proof](finance/justificatif.png) → [Payment and deduction](finance/deduction.png). Adding the document keeps the purchase and payment date. |
| Banque | [Transactions](finance/banque.png) → [Actions](finance/actions-banque.png) → [Change match](finance/rapprochement.png). Open the [chart](finance/tresorerie.png) from the total or one account. Compare the total to the previous closing balance [above](finance/solde.png), [equal](finance/solde-stable.png) and [below](finance/solde-baisse.png). |
| Déclarations | [Previous month](finance/declarations.png) → [Urssaf](finance/urssaf.png) or [TVA](finance/tva.png) → [Filing recorded](finance/depot.png) → [Confirm payment](finance/paiement.png). Return to the same table. Completed rows leave the quick actions. |
| Paramètres | [Channels](finance/canaux.png) and [payment methods](finance/modes.png) share the vocabulary editor and [replacement](finance/remplacement.png). [Display](finance/affichage.png) sets the opening period. [Business](finance/entreprise.png) holds dates and activities. |

## Finance V19 (earlier reference)

These are captures of the [approved Finance prototype](https://github.com/alekece/acebau-aio/issues/558)
in French with fictional data, at 1440 × 900 and, where shown, 390 × 844. Follow the links for the screen
being changed. Compare the affected controls and transitions, including what happens after a click or keypress.

| Screen | Reference states | Interaction to check |
| --- | --- | --- |
| Comptabilité | [Vue d’ensemble](finance-v19/overview.png) | Start across all activities and months. Changing the activity keeps the six indicators. Open a pending action in its filtered list. |
| Livre de recettes | [List](finance-v19/receipts.png) · [Narrow](finance-v19/receipts-small.png) · [Receipt](finance-v19/receipt.png) | Activate a row with mouse or keyboard. Open a page with a breadcrumb and the original alongside the details. Back restores search, filters, sort and page. |
| Factures | [List](finance-v19/invoices.png) · [Narrow](finance-v19/invoices-small.png) · [Awaiting payment](finance-v19/invoice.png) | Open an unpaid invoice. Keep the original in view while recording payment. Check the action at the foot of the form, zoom, print and the status on return. |
| Livre des dépenses | [List](finance-v19/purchases.png) · [Selection](finance-v19/selection.png) · [Narrow selection](finance-v19/selection-small.png) · [Purchase](finance-v19/purchase.png) | Select two purchases, one without proof. Check the two counts and the ZIP contents. Extend the selection to every matching page, then clear it. |
| Banque | [Accounts and movements](finance-v19/bank.png) | Accounts are informational. Confirm or ignore a suggestion inline, then return it to « À classer ». |
| Déclarations | [List](finance-v19/returns.png) · [TVA](finance-v19/vat.png) · [Urssaf](finance-v19/urssaf.png) | Open a month, inspect the source of a figure and return to the same period and filtered list. |

### Decisions since V19

- [Accounting book names](https://github.com/alekece/acebau-aio/issues/656) use « Livre des recettes » and
  « Registre des achats » across tabs, breadcrumbs and accessible headings. The English names are “Receipts book”
  and “Purchase register”.
- [Receipts and invoice lists](https://github.com/alekece/acebau-aio/issues/637) preserve correction history
  and keep the outstanding balance out of the V1 invoice table. The original and the payment history remain accessible.
- [Column preferences](https://github.com/alekece/acebau-aio/issues/638) survive reload separately per table.
  Compare defaults in a fresh browser profile as well as an existing choice.
- [Collection dates](https://github.com/alekece/acebau-aio/issues/639) take priority over due dates in the
  invoice list. A missing payment has no collection date.
- [Delete icons](https://github.com/alekece/acebau-aio/pull/626) stay neutral at rest. The older red icons in
  the captures do not override the shared style.
