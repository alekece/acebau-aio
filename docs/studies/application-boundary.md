# Application boundary for REST and MCP

Keep use-case coordination inside `acebau-api`. In the planned path, an MCP tool calls the same REST endpoints
as the web app. Each request runs the corresponding API workflow. [Architecture](../ARCHITECTURE.md)

Both traces describe [the implementation at 6f6006b](https://github.com/alekece/acebau-aio/tree/6f6006b).

## Read a machine's hourly cost

- **HTTP.** `GET /api/machines/{id}` extracts the machine ID and returns a `MachineResponse` as JSON.
  An uncomputable cost appears as `null`. [Machine route](../../crates/api/src/routes/machines.rs)
- **SQL.** The handler reads the expanded machine and then settings. The first query joins the model and
  environment and counts all machines sharing that environment. Each query uses the pool independently.
  [Machine repository](../../crates/database/src/models/machine.rs), [settings](../../crates/database/src/models/settings.rs)
- **Domain.** `Expanded<Machine>::hourly_cost` is a pure calculation over the expanded record and overhead
  rate, using exact quantities from `acebau-unit`. It applies overhead to electricity and amortization, then
  adds the machine's share of fixed costs. [Machine model code](../../crates/database/src/models/machine.rs)

## Change a printed piece version's file

- **HTTP.** `PATCH /api/printed-pieces/{id}/versions/{version_id}` extracts both IDs and the JSON patch,
  then returns the saved record or an API error. [Printed piece route](../../crates/api/src/routes/printed_pieces.rs)
- **Domain.** The typed version patch keeps omitted fields and clears fields set to `null`.
  [Version model](../../crates/database/src/models/printed_piece_version.rs)
- **SQL.** The handler owns the outer transaction. It checks version ownership, reads the old file metadata,
  applies the patch and finds content keys that no file record still holds. In a savepoint, the version
  repository locks the row, applies the typed patch and removes the old metadata if no version holds it.
  [Version repository](../../crates/database/src/models/printed_piece_version.rs),
  [file repository](../../crates/database/src/models/file.rs), [transaction](../../crates/database/src/database.rs)
- **Storage.** A replacement file is referenced by its existing ID. After commit, `Files::discard` asks
  `acebau-storage` to delete unreferenced content by key. A deletion failure is logged and leaves the
  content unreachable. [File coordination](../../crates/api/src/files.rs)

The metadata read precedes the version lock, so a concurrent replacement can change which file the operation
releases. [The cleanup proposal](https://github.com/alekece/acebau-aio/pull/174) moves this transaction into
the repository. It identifies released keys from the actual mutation. The API still coordinates storage after commit.

## Recommendation

Keep the cost calculation on the model and the persistence rules in the repositories. The machine read is
small enough to assemble in the handler. If the version workflow needs reuse, coordinate the repository call and
post-commit cleanup in a private API operation taking typed inputs. The route can handle Axum extraction,
response shaping and error conversion.

An application crate would let two Rust callers share typed operations, at the cost of a new public Rust API
to maintain. Extract it only when a second caller needs direct Rust access. Both callers would depend on the
application crate, which would own the orchestration and depend on `acebau-database` and `acebau-storage`.
The REST adapter would own the HTTP types.
