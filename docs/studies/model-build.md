# Building the model without SQLx

Keep the model and persistence together for now. At `6f6006b`, `cargo tree --locked --workspace -i acebau-database`
shows one dependent, `acebau-api`, which needs PostgreSQL. The web app and planned MCP server use HTTP.
Revisit this if a Rust application needs to calculate costs offline. A migration would need a separate decision.

## What runs without PostgreSQL

[`list_machines`](../../crates/api/src/routes/machines.rs) reads expanded machines and settings.
The [query](../../crates/database/src/models/machine.rs) joins the model and environment and counts all machines
in that environment, even when the list is filtered. `MachineResponse::new` passes the overhead rate to
`Expanded<Machine>::hourly_cost`. From there, `acebau-unit` arithmetic applies overhead to electricity and
amortization, then adds the machine's share of fixed costs. The calculation itself needs no connection.

In a disposable copy I kept the machine, machine model, environment, their value types and expansion and validation
traits. I removed storage code and SQLx derives, used the environment validation error directly and supplied the
default overhead (0.3) in the tests. I dropped the direct SQLx dependency and `acebau-unit/sqlx`, leaving the other
dependencies unchanged, then refreshed the lockfile offline.

Both the original and the extracted subset passed all four hourly cost tests, including the shared cost of
€0.9692367841/h for two machines. The normal and build graphs contained 142 and 63 distinct package versions
respectively, including the root. The subset had no SQLx packages. The experiment covered only the machine calculation
and did not measure build times.

```sh
cargo test --locked -p acebau-database --lib hourly_cost
cargo tree --locked -p acebau-database -e normal,build --prefix none | awk '{print $1,$2}' | sort -u | wc -l
```

## Options

- **Current crate.** Hourly cost tests already run without a database server. They compile SQLx, but queries, validation
  and row mappings evolve together with one build configuration for persistence.
- **Additive feature.** Enable `sqlx = ["dep:sqlx", "acebau-unit/sqlx"]` by default to preserve current builds.
  Gate queries, migrations, storage errors, `Type` and `FromRow` derives, their attributes and manual codecs.
  Keep `serde` and `utoipa` independent. Test the model separately with `--no-default-features` because Cargo
  unifies features across normal dependencies built together. Selecting the API too would turn SQLx back on.
- **Separate domain crate.** A standalone dependency boundary avoids scattering feature checks through models.
  Rust's orphan rules prevent the database crate from implementing SQLx's `Type` for a domain-owned `MachineId`
  or `FromRow` for a domain-owned `Machine`. Local row types or wrappers would need conversions and tests as
  fields change. Enabling optional derives in the domain crate would bring back the feature maintenance above.
