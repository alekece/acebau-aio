use std::{future::Future, time::Duration};

use deranged::RangedU32;
use sqlx::{Connection as _, PgConnection, PgPool, Postgres, migrate::MigrateDatabase, postgres::PgPoolOptions};
use url::Url;

use crate::{
    Error, Handle, IsolationLevel, MIGRATOR,
    handle::{AsRepository, AsSingleton, AsView},
};

/// How the connection pool behaves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DatabaseOptions {
    /// The most connections open at once.
    pub max_connections: RangedU32<1, 100>,
    /// How long an operation waits for a free connection before failing.
    pub acquire_timeout: Duration,
}

/// At most 10 connections, waited for 5 seconds so an unreachable database is reported quickly.
impl Default for DatabaseOptions {
    fn default() -> Self {
        Self {
            max_connections: RangedU32::new_static::<10>(),
            acquire_timeout: Duration::from_secs(5),
        }
    }
}

/// Handle to the database, over its connection pool or, as a [`Transaction`], over one of its transactions.
/// Cloning the pool handle is cheap and reuses the same connections.
// Not `Debug`: the connection options hold the password.
#[derive(Clone)]
pub struct Database<T = PgPool> {
    inner: T,
}

/// Handle to a transaction: what runs through it is kept only once it commits, and undone when it is dropped
/// uncommitted.
pub type Transaction<'a> = Database<IsolatedTransaction<'a>>;

/// A transaction and the isolation level it runs at.
pub struct IsolatedTransaction<'a> {
    inner: sqlx::Transaction<'a, Postgres>,
    isolation_level: IsolationLevel,
}

/// Lends what runs one query, for as long as `'e`: the pool or the transaction's connection.
pub trait Executor<'e> {
    /// What runs one query.
    type Executor: sqlx::PgExecutor<'e>;

    /// Lends what runs the next query.
    fn executor(&'e mut self) -> Self::Executor;
}

/// A connection to the database, over the pool or in a transaction, that runs queries and begins transactions.
pub trait Connection: Send + for<'e> Executor<'e> {
    /// Begins a transaction at read committed, or a savepoint inside the current transaction, at its level:
    /// committing the savepoint then keeps its changes only once the enclosing transaction commits.
    fn begin(&mut self) -> impl Future<Output = Result<Transaction<'_>, Error>> + Send;

    /// Begins a transaction at `isolation`, or a savepoint inside the current transaction, as [`Connection::begin`]
    /// does. Fails with [`Error::IsolationLevel`] when the current transaction runs at a weaker level than
    /// `isolation`.
    fn begin_with(&mut self, isolation: IsolationLevel) -> impl Future<Output = Result<Transaction<'_>, Error>> + Send;

    /// The repository of the values of type `T`, read through this connection and written when they are entities.
    fn repository<T>(&mut self) -> Handle<'_, Self, T, AsRepository>
    where
        Self: Sized,
    {
        Handle::new(self)
    }

    /// The view of the values of type `T`, read through this connection.
    fn view<T>(&mut self) -> Handle<'_, Self, T, AsView>
    where
        Self: Sized,
    {
        Handle::new(self)
    }

    /// The value of type `T` stored at most once, read and written through this connection.
    fn singleton<T>(&mut self) -> Handle<'_, Self, T, AsSingleton>
    where
        Self: Sized,
    {
        Handle::new(self)
    }
}

impl Database {
    /// Connects to the database at `url` with the default options and applies the migrations it lacks.
    pub async fn connect(url: &Url) -> Result<Self, Error> {
        Self::connect_with(url, DatabaseOptions::default()).await
    }

    /// Connects to the database at `url` with `options` and applies the migrations it lacks.
    pub async fn connect_with(url: &Url, options: DatabaseOptions) -> Result<Self, Error> {
        let pool = PgPoolOptions::new()
            .max_connections(options.max_connections.get())
            .acquire_timeout(options.acquire_timeout)
            .connect(url.as_str())
            .await
            .map_err(Error::Connect)?;

        MIGRATOR.run(&pool).await.map_err(Error::Migrate)?;

        Ok(Self { inner: pool })
    }

    /// Deletes the database at `url` with everything it holds, then creates it again, empty. Fails with
    /// [`Error::Recreate`] when the server refuses either step.
    pub async fn recreate(url: &Url) -> Result<(), Error> {
        Postgres::force_drop_database(url.as_str())
            .await
            .map_err(Error::Recreate)?;

        Postgres::create_database(url.as_str()).await.map_err(Error::Recreate)
    }

    /// Checks that the database is reachable.
    pub async fn ping(&self) -> Result<(), Error> {
        sqlx::query("SELECT 1").execute(&self.inner).await?;

        Ok(())
    }
}

impl From<PgPool> for Database {
    fn from(pool: PgPool) -> Self {
        Self { inner: pool }
    }
}

impl<'e> Executor<'e> for Database {
    type Executor = &'e PgPool;

    fn executor(&'e mut self) -> &'e PgPool {
        &self.inner
    }
}

impl Connection for Database {
    async fn begin(&mut self) -> Result<Transaction<'_>, Error> {
        self.begin_with(IsolationLevel::default()).await
    }

    async fn begin_with(&mut self, isolation: IsolationLevel) -> Result<Transaction<'_>, Error> {
        Ok(Database {
            inner: IsolatedTransaction {
                inner: self.inner.begin_with(isolation.begin_statement()).await?,
                isolation_level: isolation,
            },
        })
    }
}

impl Transaction<'_> {
    /// The isolation level the transaction runs at.
    pub fn isolation_level(&self) -> IsolationLevel {
        self.inner.isolation_level
    }

    /// Keeps what ran in the transaction.
    pub async fn commit(self) -> Result<(), Error> {
        Ok(self.inner.inner.commit().await?)
    }

    /// Undoes what ran in the transaction.
    pub async fn rollback(self) -> Result<(), Error> {
        Ok(self.inner.inner.rollback().await?)
    }
}

impl<'e> Executor<'e> for Transaction<'_> {
    type Executor = &'e mut PgConnection;

    fn executor(&'e mut self) -> &'e mut PgConnection {
        &mut self.inner.inner
    }
}

impl Connection for Transaction<'_> {
    async fn begin(&mut self) -> Result<Transaction<'_>, Error> {
        let isolation_level = self.isolation_level();

        Ok(Database {
            inner: IsolatedTransaction {
                inner: self.inner.inner.begin().await?,
                isolation_level,
            },
        })
    }

    async fn begin_with(&mut self, isolation: IsolationLevel) -> Result<Transaction<'_>, Error> {
        let actual = self.isolation_level();

        if actual < isolation {
            return Err(Error::IsolationLevel {
                required: isolation,
                actual,
            });
        }

        self.begin().await
    }
}

#[cfg(test)]
mod tests {
    use std::num::NonZeroUsize;

    use acebau_unit::{PricePerEnergy, PricePerTime, Scalar};
    use rust_decimal::dec;

    use super::*;
    use crate::{
        Entity, PageQuery,
        models::{Environment, EnvironmentId, EnvironmentPatch, Settings},
        types::{NonBlank, NonNegative, Percentage},
        views::FilamentBrand,
    };

    /// `future`, which must be `Send`, as an API handler's or a spawned task's is.
    fn send<F: Future + Send>(future: F) -> F {
        future
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn invalid_current_versions_do_not_abort_the_callers_transaction(pool: PgPool) {
        use crate::{
            models::{PrintedPiece, PrintedPiecePatch, PrintedPieceVersionId, Product, ProductPatch, ProductVersionId},
            testing::{piece, product},
        };

        let mut database = Database::from(pool);
        let other = crate::testing::store_catalogue(&mut database).await;
        let mut transaction = database.begin().await.unwrap();

        let product = transaction
            .repository::<Product>()
            .insert(&product("Shelf"))
            .await
            .unwrap();

        let piece = transaction
            .repository::<PrintedPiece>()
            .insert(&piece("Foot"))
            .await
            .unwrap();

        let product_patch = ProductPatch {
            current_version_id: Some(ProductVersionId(other.product_version)),
            ..Default::default()
        };

        assert!(matches!(
            transaction
                .repository::<Product>()
                .patch(product.id, product_patch)
                .await,
            Err(Error::ForeignKeyViolation)
        ));

        let piece_patch = PrintedPiecePatch {
            current_version_id: Some(PrintedPieceVersionId(other.printed_piece_version)),
            ..Default::default()
        };

        assert!(matches!(
            transaction
                .repository::<PrintedPiece>()
                .patch(piece.id, piece_patch)
                .await,
            Err(Error::ForeignKeyViolation)
        ));

        transaction.commit().await.unwrap();
        assert_eq!(
            database.repository::<Product>().fetch_by_id(product.id).await.unwrap(),
            product
        );
        assert_eq!(
            database
                .repository::<PrintedPiece>()
                .fetch_by_id(piece.id)
                .await
                .unwrap(),
            piece
        );
    }

    /// A valid environment named `name`.
    fn environment(name: &str) -> Environment {
        Environment {
            name: NonBlank::new(name).unwrap(),
            electricity_price: NonNegative::new(PricePerEnergy::from_euros_per_kilowatt_hour(dec!(0.2))).unwrap(),
            usage: Percentage::new(Scalar::from_number(dec!(0.35))).unwrap(),
            fixed_costs: None,
            labour_rate: NonNegative::new(PricePerTime::from_euros_per_hour(20)).unwrap(),
        }
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn writes_in_a_callers_transaction_are_undone_with_it(pool: PgPool) {
        let mut database = Database::from(pool);
        let mut transaction = database.begin().await.unwrap();
        let lodge = environment("Lodge").validate(&Default::default()).unwrap();

        let id = transaction.repository::<Environment>().insert(&lodge).await.unwrap().id;

        // The update begins its own transaction, which becomes a savepoint in the caller's.
        let patch = EnvironmentPatch {
            name: Some(NonBlank::new("Bramble").unwrap()),
            ..Default::default()
        };

        let updated = transaction.repository::<Environment>().patch(id, patch).await.unwrap();

        assert_eq!(updated.data.name, NonBlank::new("Bramble").unwrap());

        transaction.rollback().await.unwrap();

        let environments = database.repository::<Environment>().fetch_all().await.unwrap();

        assert!(environments.is_empty());
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn a_future_that_must_be_send_writes_through_a_transaction_and_its_savepoint(pool: PgPool) {
        let mut database = Database::from(pool);
        let lodge = environment("Lodge").validate(&Default::default()).unwrap();
        let bramble = environment("Bramble").validate(&Default::default()).unwrap();

        let task = send({
            let mut database = database.clone();

            async move {
                let mut transaction = database.begin().await?;

                transaction.repository::<Environment>().insert(&lodge).await?;

                let mut savepoint = transaction.begin().await?;

                savepoint.repository::<Environment>().insert(&bramble).await?;
                savepoint.commit().await?;
                transaction.commit().await
            }
        });

        task.await.unwrap();

        let environments = database.repository::<Environment>().fetch_all().await.unwrap();

        assert_eq!(
            environments
                .iter()
                .map(|record| record.data.name.clone())
                .collect::<Vec<_>>(),
            [NonBlank::new("Bramble").unwrap(), NonBlank::new("Lodge").unwrap()]
        );
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn a_handle_reads_and_writes_the_values_of_the_type_it_is_asked_for(pool: PgPool) {
        let mut database = Database::from(pool);
        let lodge = environment("Lodge").validate(&Default::default()).unwrap();

        let patch = EnvironmentPatch {
            name: Some(NonBlank::new("Bramble").unwrap()),
            ..Default::default()
        };

        let task = send({
            let mut database = database.clone();

            async move {
                let mut transaction = database.begin().await?;
                let id = transaction.repository::<Environment>().insert(&lodge).await?.id;

                transaction.repository::<Environment>().patch(id, patch).await?;
                transaction.commit().await?;

                Ok::<_, Error>(id)
            }
        });

        let id = task.await.unwrap();
        let bramble = database.repository::<Environment>().fetch_by_id(id).await.unwrap();

        assert_eq!(bramble.data.name, NonBlank::new("Bramble").unwrap());
        assert_eq!(database.repository::<Environment>().count().await.unwrap(), 1);
        assert!(database.view::<FilamentBrand>().fetch_all().await.unwrap().is_empty());
        assert_eq!(
            database.singleton::<Settings>().fetch().await.unwrap(),
            Settings::default()
        );

        database.repository::<Environment>().delete(id).await.unwrap();

        assert_eq!(database.repository::<Environment>().count().await.unwrap(), 0);
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn many_records_are_read_by_their_ids_each_once_skipping_missing_ones(pool: PgPool) {
        let mut database = Database::from(pool);
        let mut ids = Vec::new();

        for name in ["Lodge", "Bramble", "Valley"] {
            let entity = environment(name).validate(&Default::default()).unwrap();

            ids.push(database.repository::<Environment>().insert(&entity).await.unwrap().id);
        }

        let wanted = [ids[2], ids[0], ids[2], EnvironmentId(0)];
        let read = database.repository::<Environment>().fetch_many(&wanted).await.unwrap();

        assert_eq!(
            read.iter().map(|record| record.id).collect::<Vec<_>>(),
            [ids[0], ids[2]],
            "Lodge then Valley, ordered by name"
        );
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn transactions_begin_at_read_committed_or_the_level_asked(pool: PgPool) {
        let mut database = Database::from(pool);

        for (asked, level, shown) in [
            (None, IsolationLevel::ReadCommitted, "read committed"),
            (
                Some(IsolationLevel::RepeatableRead),
                IsolationLevel::RepeatableRead,
                "repeatable read",
            ),
        ] {
            let mut transaction = match asked {
                Some(asked) => database.begin_with(asked).await.unwrap(),
                None => database.begin().await.unwrap(),
            };

            let running: String = sqlx::query_scalar("SHOW transaction_isolation")
                .fetch_one(transaction.executor())
                .await
                .unwrap();

            assert_eq!(transaction.isolation_level(), level);
            assert_eq!(running, shown);
        }
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn a_transaction_joins_work_only_up_to_its_own_isolation_level(pool: PgPool) {
        let mut database = Database::from(pool);
        let mut transaction = database.begin_with(IsolationLevel::RepeatableRead).await.unwrap();

        let savepoint = transaction.begin_with(IsolationLevel::ReadCommitted).await.unwrap();

        assert_eq!(savepoint.isolation_level(), IsolationLevel::RepeatableRead);

        drop(savepoint);

        let refused = transaction.begin_with(IsolationLevel::Serializable).await;

        assert!(matches!(
            refused,
            Err(Error::IsolationLevel {
                required: IsolationLevel::Serializable,
                actual: IsolationLevel::RepeatableRead,
            })
        ));
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn a_page_is_read_at_repeatable_read_so_a_read_committed_transaction_refuses_it(pool: PgPool) {
        let mut database = Database::from(pool);
        let mut read_committed = database.begin().await.unwrap();
        let page = PageQuery::Page {
            limit: NonZeroUsize::new(10).unwrap(),
            offset: 0,
        };

        let refused = read_committed.repository::<Environment>().fetch_page(page).await;

        assert!(matches!(
            refused,
            Err(Error::IsolationLevel {
                required: IsolationLevel::RepeatableRead,
                actual: IsolationLevel::ReadCommitted,
            })
        ));
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn a_repeatable_read_transaction_counts_and_scans_the_same_values(pool: PgPool) {
        let mut database = Database::from(pool.clone());
        let lodge = environment("Lodge").validate(&Default::default()).unwrap();
        let bramble = environment("Bramble").validate(&Default::default()).unwrap();

        database.repository::<Environment>().insert(&lodge).await.unwrap();

        let mut transaction = database.begin_with(IsolationLevel::RepeatableRead).await.unwrap();
        let total = transaction.repository::<Environment>().count().await.unwrap();

        Database::from(pool)
            .repository::<Environment>()
            .insert(&bramble)
            .await
            .unwrap();

        let size = NonZeroUsize::new(10).unwrap();

        let records = transaction
            .repository::<Environment>()
            .fetch_scan(0, size)
            .await
            .unwrap();

        assert_eq!(
            (total, records.len()),
            (1, 1),
            "a value committed between the two reads is in neither"
        );
    }
}
