# Repository behavior

Use a fresh migrated database per test. Seed a matching row and a near miss, then check the returned identities
and count against those fixtures. For pagination, include a tie at the page boundary and check for gaps or repeats
under the documented ordering.

For a rejected update, fetch the row again and compare it with its original state. Run the same assertions through
the pool and a caller's transaction when both promise the same behavior.
