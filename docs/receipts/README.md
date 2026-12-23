# Rehearse the receipts migration

From the repository root with Docker running and Python 3.9 or later, run

```sh
cargo build --locked --bin acebau-api --bin acebau-mcp
python3 docs/receipts/rehearse.py
```

The rehearsal reads only [the synthetic workbook](synthetic.xlsx). It starts a disposable
PostgreSQL container, a local API and an MCP server. It takes no destination or input path.
Keep private books and any live migration outside this repository.

The legacy date is the collection date. Each source reference identifies one collection.
Row 3 repeats OLD-01 (€10.05 HT, €2.01 VAT, €12.06 TTC). OLD-02 has the same date and
amounts but its own reference. Row 7, OLD-05 (€15 HT, €3 VAT, €18 TTC), needs an activity
decision for “Other”. Both previews flag rows 3 and 7 before writing.

The first pass creates four collections. The second reads the book again and skips matching
receipts even if the previous create response was lost. A conflicting reference fails the
rehearsal. This assumes one writer and a complete book in one page.

Each fresh export must match the accepted rows and these monthly totals.

| Period | Activity | Count | HT (€) | VAT (€) | TTC (€) |
| --- | --- | ---: | ---: | ---: | ---: |
| 2019-12 | Design | 2 | 20.10 | 4.02 | 24.12 |
| 2020-01 | Design | 1 | 45.00 | 9.00 | 54.00 |
| 2020-01 | Sales | 1 | 20.00 | 4.00 | 24.00 |
| Total | | 4 | 85.10 | 17.02 | 102.12 |
