# File ownership

Use a temporary directory per test, as in [storage.rs](../../../../crates/storage/src/storage.rs).
For API operations, inspect [TestApp](../../../../crates/api/src/testing.rs)'s own storage directory.
Store distinct bytes so a wrong file cannot pass a presence check.

Force a failed replacement and read the original bytes back. Check the stored reference too. After a successful
replacement, check that any other owner can still read its file. Assert deletion only at the point the cleanup
contract guarantees it.
