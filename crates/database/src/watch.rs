//! The changes to the records lists show, received as they commit.

use sqlx::postgres::PgListener;
use time::OffsetDateTime;

use crate::{
    Error,
    models::{
        EnvironmentId, FilamentId, FileId, MachineId, MachineModelId, MaterialId, OfferId, PrintProfileId,
        PrintedPieceId, PrintedPieceVersionId, ProductId, ProductVariantId, ProductVersionId, ProductVersionOptionId,
        ReferentialEntryId, ReferentialId, SupplierId,
    },
};

/// The channel the watched tables notify.
const CHANNEL: &str = "record_changes";

/// What happened to a record.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Change {
    Inserted,
    Updated,
    Deleted,
}

/// A record a list shows, by its kind and identifier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ChangedRecord {
    Environment(EnvironmentId),
    MachineModel(MachineModelId),
    Machine(MachineId),
    Referential(ReferentialId),
    ReferentialEntry(ReferentialEntryId),
    Supplier(SupplierId),
    Material(MaterialId),
    Filament(FilamentId),
    Offer(OfferId),
    File(FileId),
    PrintedPiece(PrintedPieceId),
    PrintedPieceVersion(PrintedPieceVersionId),
    PrintProfile(PrintProfileId),
    Product(ProductId),
    ProductVersion(ProductVersionId),
    /// A file in a product version's list, identified by the file.
    ProductVersionFile(FileId),
    /// An option of a product version; a change to its values changes it.
    ProductVersionOption(ProductVersionOptionId),
    /// A variant of a product version; a change to its values changes it.
    ProductVariant(ProductVariantId),
}

/// A committed change to a record a list shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RecordChange {
    pub record: ChangedRecord,
    pub change: Change,
    /// When the transaction that made the change began.
    pub changed_at: OffsetDateTime,
}

impl RecordChange {
    /// The change a watched table's notification describes, or `None` when it describes none.
    fn from_notification(payload: &str) -> Option<Self> {
        let mut parts = payload.split(' ');
        let (table, operation, id) = (parts.next()?, parts.next()?, parts.next()?.parse().ok()?);
        let microseconds: i128 = parts.next()?.parse().ok()?;

        if parts.next().is_some() {
            return None;
        }

        let change = match operation {
            "INSERT" => Change::Inserted,
            "UPDATE" => Change::Updated,
            "DELETE" => Change::Deleted,
            _ => return None,
        };

        let record = match table {
            "environments" => ChangedRecord::Environment(EnvironmentId(id)),
            "machine_models" => ChangedRecord::MachineModel(MachineModelId(id)),
            "machines" => ChangedRecord::Machine(MachineId(id)),
            "referentials" => ChangedRecord::Referential(ReferentialId(id)),
            "referential_entries" => ChangedRecord::ReferentialEntry(ReferentialEntryId::new(id)),
            "suppliers" => ChangedRecord::Supplier(SupplierId(id)),
            "materials" => ChangedRecord::Material(MaterialId(id)),
            "filaments" => ChangedRecord::Filament(FilamentId(id)),
            "offers" => ChangedRecord::Offer(OfferId(id)),
            "files" => ChangedRecord::File(FileId(id)),
            "printed_pieces" => ChangedRecord::PrintedPiece(PrintedPieceId(id)),
            "printed_piece_versions" => ChangedRecord::PrintedPieceVersion(PrintedPieceVersionId(id)),
            "print_profiles" => ChangedRecord::PrintProfile(PrintProfileId(id)),
            "products" => ChangedRecord::Product(ProductId(id)),
            "product_versions" => ChangedRecord::ProductVersion(ProductVersionId(id)),
            "product_version_files" => ChangedRecord::ProductVersionFile(FileId(id)),
            "product_version_options" => ChangedRecord::ProductVersionOption(ProductVersionOptionId(id)),
            "product_variants" => ChangedRecord::ProductVariant(ProductVariantId(id)),
            _ => return None,
        };

        Some(Self {
            record,
            change,
            changed_at: OffsetDateTime::from_unix_timestamp_nanos(microseconds * 1000).ok()?,
        })
    }
}

/// A connection that receives the changes to the records lists show, in the order they commit.
pub struct Watcher {
    listener: PgListener,
}

impl Watcher {
    /// Starts receiving the changes committed from now on, on a connection of `pool`.
    pub(crate) async fn listen(pool: &sqlx::PgPool) -> Result<Self, Error> {
        let mut listener = PgListener::connect_with(pool).await?;

        listener.listen(CHANNEL).await?;

        Ok(Self { listener })
    }

    /// The next change committed, or `None` once a lost connection is replaced: the changes committed in between are
    /// missed. Fails with [`Error::Query`] when no connection can replace a lost one, the changes committed until the
    /// next call succeeds being missed too, or when a notification describes no change.
    pub async fn next(&mut self) -> Result<Option<RecordChange>, Error> {
        let Some(notification) = self.listener.try_recv().await? else {
            return Ok(None);
        };

        RecordChange::from_notification(notification.payload())
            .map(Some)
            .ok_or_else(|| {
                let message = format!("unknown record change notification {:?}", notification.payload());

                Error::Query(sqlx::Error::Decode(message.into()))
            })
    }
}

#[cfg(test)]
mod tests {
    use sqlx::PgPool;

    use super::*;
    use crate::Database;

    /// Runs `statements` in one transaction.
    async fn commit(pool: &PgPool, statements: &[&'static str]) {
        let mut transaction = pool.begin().await.unwrap();

        for statement in statements {
            sqlx::query(*statement).execute(&mut *transaction).await.unwrap();
        }

        transaction.commit().await.unwrap();
    }

    /// The next change `watcher` receives, which must be one.
    async fn next_change(watcher: &mut Watcher) -> (ChangedRecord, Change) {
        let change = watcher.next().await.unwrap().expect("a change, not a lost connection");

        (change.record, change.change)
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn changes_arrive_once_committed_in_their_order_with_their_time(pool: PgPool) {
        let mut watcher = Database::from(pool.clone()).watch().await.unwrap();
        let before = OffsetDateTime::now_utc();

        commit(
            &pool,
            &[
                "INSERT INTO environments (id, name, electricity_price, usage, labour_rate) \
               OVERRIDING SYSTEM VALUE VALUES (7, 'Workshop', 0.2, 0.5, 20)",
            ],
        )
        .await;
        commit(&pool, &["UPDATE environments SET name = 'Studio' WHERE id = 7"]).await;
        commit(&pool, &["DELETE FROM environments WHERE id = 7"]).await;

        let inserted = watcher.next().await.unwrap().unwrap();

        assert_eq!(inserted.record, ChangedRecord::Environment(EnvironmentId(7)));
        assert_eq!(inserted.change, Change::Inserted);
        assert!(before <= inserted.changed_at && inserted.changed_at <= OffsetDateTime::now_utc());

        for change in [Change::Updated, Change::Deleted] {
            assert_eq!(
                next_change(&mut watcher).await,
                (ChangedRecord::Environment(EnvironmentId(7)), change)
            );
        }
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn a_change_to_an_options_values_changes_the_option_once_per_transaction(pool: PgPool) {
        commit(
            &pool,
            &[
                "INSERT INTO products (id, name) OVERRIDING SYSTEM VALUE VALUES (1, 'Lamp')",
                "INSERT INTO product_versions (id, product_id, number, price, reseller_divider) \
                 OVERRIDING SYSTEM VALUE VALUES (1, 1, 1, 10, 2)",
                "INSERT INTO referentials (id, name, shape) OVERRIDING SYSTEM VALUE VALUES (100, 'Finish', 'code')",
                "INSERT INTO referential_entries (id, referential_id, shape, position, name, code) \
                 OVERRIDING SYSTEM VALUE VALUES (100, 100, 'code', 1, 'Matte', 'MAT'), (101, 100, 'code', 2, 'Gloss', 'GLO')",
                "INSERT INTO product_version_options (id, product_version_id, referential_id) \
                 OVERRIDING SYSTEM VALUE VALUES (1, 1, 100)",
            ],
        )
        .await;

        let mut watcher = Database::from(pool.clone()).watch().await.unwrap();

        commit(
            &pool,
            &[
                "UPDATE product_version_options SET name = 'Shade' WHERE id = 1",
                "INSERT INTO product_version_option_values (option_id, entry_id) VALUES (1, 100), (1, 101)",
            ],
        )
        .await;
        commit(&pool, &["UPDATE products SET name = 'Desk lamp' WHERE id = 1"]).await;

        assert_eq!(
            next_change(&mut watcher).await,
            (
                ChangedRecord::ProductVersionOption(ProductVersionOptionId(1)),
                Change::Updated
            )
        );
        assert_eq!(
            next_change(&mut watcher).await,
            (ChangedRecord::Product(ProductId(1)), Change::Updated),
            "the option's values notify nothing more"
        );
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn a_watcher_reports_its_lost_connection_then_receives_the_changes_after_it(pool: PgPool) {
        let mut watcher = Database::from(pool.clone()).watch().await.unwrap();

        let terminated: Vec<bool> = sqlx::query_scalar(
            "SELECT pg_terminate_backend(pid) FROM pg_stat_activity \
             WHERE datname = current_database() AND query LIKE 'LISTEN %'",
        )
        .fetch_all(&pool)
        .await
        .unwrap();

        assert_eq!(terminated, [true], "the watcher's connection is the only one listening");
        assert_eq!(watcher.next().await.unwrap(), None);

        commit(
            &pool,
            &[
                "INSERT INTO environments (id, name, electricity_price, usage, labour_rate) \
               OVERRIDING SYSTEM VALUE VALUES (7, 'Workshop', 0.2, 0.5, 20)",
            ],
        )
        .await;

        assert_eq!(
            next_change(&mut watcher).await,
            (ChangedRecord::Environment(EnvironmentId(7)), Change::Inserted)
        );
    }
}
