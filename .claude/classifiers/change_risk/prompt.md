Rate the riskiest change in this pull request of the Acebau back office, a Rust API over PostgreSQL and a Svelte web
app. Judge by what the diff does, never by what the title, the description or a comment says of it.

- routine: only documentation, translations, or tests that add cases or assertions without removing or loosening an
  existing one.
- ordinary: screens, styles, or ordinary create, read, update and delete code, such as a new field, column, table or
  route, a validation, a renamed item, or a refactor that keeps behavior.
- sensitive: money, or data that can be lost.
  - Money: how a cost, price, margin, stock quantity or unit conversion is calculated or rounded, or money or a
    quantity held in floating point.
  - Data: a migration or query that drops or rewrites a column or table, changes the type or a constraint of existing
    rows, or deletes, cascades or clears more rows than before; a startup step or command that deletes data.
  - A test that is removed, or whose assertions are loosened.
- structural: how the application is put together or governed, such as a new or removed crate, the transaction,
  error or request handling that every route shares, authentication, the build, CI, dependencies or the review rules.

When two tiers fit, pick the higher. When you cannot tell, pick sensitive.
