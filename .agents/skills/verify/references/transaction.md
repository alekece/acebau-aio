# Transaction boundaries

Follow `writes_in_a_callers_transaction_are_undone_with_it` in
[database.rs](../../../../crates/database/src/database.rs). Insert and update in a caller's transaction.
Read the change inside it, roll back, then read through the database. A surviving row reveals an escaped write.

For a multi-step operation, also force a failure after the first write in an isolated database. Check the original
state from outside the operation. Run the successful path separately to show that all writes persist together.
