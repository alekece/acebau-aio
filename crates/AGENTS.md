# Rust

These rules apply to the Rust workspace and add to the [repository-wide rules](../AGENTS.md).

## Commands

- Format: `cargo +nightly fmt --all` (nightly is required for import grouping).
- Lint: `cargo clippy --workspace --all-targets --locked -- -D warnings`
- Test: `DATABASE_URL=postgres://acebau:acebau-local-only@127.0.0.1:5432/acebau cargo test --workspace --locked
  <filter>`, where the filter is the affected module or test; drop it for shared code. `#[sqlx::test]` only reads
  the database from `DATABASE_URL`.
- After changing dependencies: `cargo deny check licenses bans sources`, configured in `deny.toml`.

## Principles

- Business rules live in domain types and their methods, never only in a route handler or a helper. Each concept
  lives with what it describes: the data model carries its tables, types, invariants and the calculations on it;
  a responsibility large and well-defined enough gets its own crate rather than being mixed into another one's.
- Route handlers build on domain operations instead of reimplementing their rules: they read their inputs, call
  well-named operations and shape the response. They may coordinate several of them, such as the database and the
  storage.
- Read values with an identity through a repository, with its generic operations and filter, and values without one
  through a view. A sub-resource is an entity of its own, keyed by its parent. An operation every kind of record can
  have is one of the generic repository operations, with a default where most kinds share it. Compose multi-step
  operations from generic repository operations and `find` filters in one transaction; add a method on the type's
  handle only for what they cannot express, such as a read keyed by another entity.
- Make meaning explicit in types: a field value that breaks its rule cannot be built, rules spanning an entity are
  checked before it is persisted, and an unknown value is absent (`None`, `NULL`), never a sentinel such as 0.
  Stored data is read as it is, never silently normalized.
- A value that only needs a bound uses an existing generic type that expresses it, and its field's name carries its
  meaning; a newtype is for an invariant no existing type expresses.
- Persist only an entity whose whole rules have been checked; an update applies its changes to the stored entity
  and checks the result before writing it.
- Model invariants in types and validate external input at its boundary. Money and quantities use `Decimal`.
- A quantity carries its unit in its type, never in a name (`duration`, not `duration_ms`). Store it exactly, in
  the smallest unit of its dimension, so converting an input only multiplies. Store a ratio with the smallest
  numerator unit over the largest denominator unit (€/kg, €/h, €/kWh).
- Run every multi-step change in one database transaction, and the reads of one request that must agree, such as
  an existence check and the read that follows it, in one snapshot: it is part of the nominal path, not a guard
  against an unlikely race. Read them in one query when that query makes sense on its own and serves several
  callers; otherwise read through the repositories in one repeatable-read transaction rather than writing a query
  for a single use.
- One responsibility per crate: the data model with its persistence; exact units; stored file contents; only the
  HTTP layer knows HTTP. Serialization and API descriptions stay optional features.
- A new table gets its own migration. A migration merged on `main` never changes: a change to a table adds a new
  one.
- Every failed API request answers with the shared error response and its stable code.

## Conventions

- Use free functions only where a framework requires them (`main`, Axum handlers) and in tests. Put behavior on
  the type that owns the data, a trait or an extension trait.
- Inline a function or method called from a single place unless it gives a distinct responsibility a meaningful
  boundary or its name tells what its body does not.
- Import the items a module uses instead of writing their path at each use; rename one with `as` when two names
  collide.
- Name variables for the values they hold. Group related statements; use blank lines around control flow, after
  `let` groups and before return expressions, except when the expression stands alone. A `let` whose value is a
  multi-line call chain or block stands alone, with a blank line before and after.
- A module groups the types, traits and functions of one scope; split it into submodules only when it grows large.
- Within a file: type aliases, constants, errors, types, traits, implementations, then handlers. Keep each type's
  impls under it. Prefer a widely used crate over hand-written boilerplate.
- Prefer a function, a method, a trait or a parameterized query to a `macro_rules!`: they keep their types visible.
  A macro stays private to the module that declares it and is used only there, unless it is part of a library's
  public interface.
- Give a flag or a group of values its own enum or struct rather than a `bool` or a tuple whose meaning only the
  call site tells.
- A reusable value type offers the usual traits that make sense for it: comparison, ordering, hashing, display,
  and serialization both ways.
- A module names its error variants after what happened in its own domain, and groups causes that are the same
  event.
- Keep build outputs through review and fixes. Run `cargo clean` only when retiring your own worktree, once all
  builds and tests have stopped and you know the target directory belongs exclusively to that worktree.
