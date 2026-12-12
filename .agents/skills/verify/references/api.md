# HTTP contracts

Send requests through [TestApp](../../../../crates/api/src/testing.rs) with an isolated database for persisted
state. Check status and response shape on success, then change one field to an invalid value. Check the shared
error body and stable code, and read back the resource to catch a write that survived the error.

For a route or type change, run `pnpm --dir web openapi` and compare the generated schema and client types with
the observed responses, including optional fields and units.
