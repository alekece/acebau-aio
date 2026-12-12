//! Register each repository in a named SQLx test in `contracts/fixtures.rs`. Supply three inputs with their
//! expected persisted data, a projection for that data, a patch, its expected effect and the natural sort key.
//! The first record is deleted, the second is patched, and the third inserted. The second must also be deletable
//! after all three writes. Choose values whose natural order differs from insertion order where possible.
//! Any seeded rows must sort before the two survivors. Call `expanded` for every expanded representation.
//!
//! Register views with `view` and singletons with `singleton`. To audit omissions, compare the fixture calls
//! against `rg '^impl.*(Repository|View|Singleton)<' crates/database/src/{models,views}`.
//! Keep domain-specific validation, filter semantics and metadata calculations in their own tests.

mod fixtures;

use std::{any::type_name, fmt::Debug, num::NonZeroUsize};

use crate::{
    Connection, Database, Entity, Error, Expandable, Expanded, Identity, IsolationLevel, PageQuery, ReadOnlyRepository,
    Record, Repository, Singleton, Transaction, View,
};

struct RepositoryRows<E: Entity> {
    records: Vec<Record<E>>,
    deleted: E::Id,
    updated: E::Id,
}

async fn repository<E: Entity + Clone + Debug + Eq + Send, K: Ord, D: Debug + Eq>(
    database: &mut Database,
    [remove, change, add]: [(E::New, D); 3],
    inserted_data: fn(&E) -> D,
    patch: fn() -> E::Patch,
    apply: fn(&mut E),
    key: fn(&Record<E>) -> &K,
) -> RepositoryRows<E>
where
    E::Id: Copy + Debug + Eq + Send,
    Database: Repository<E>,
    for<'a> Transaction<'a>: Repository<E>,
{
    let mut expected = database.repository::<E>().fetch_all().await.unwrap();
    let removed = check_insert(database, &remove, inserted_data).await;
    let mut changed = check_insert(database, &change, inserted_data).await;
    let before = database.repository::<E>().fetch_all().await.unwrap();
    let mut observer = database.clone();
    let mut transaction = database.begin().await.unwrap();

    apply(&mut changed.data);
    writes(&mut transaction, &add, inserted_data, &changed, patch, removed.id).await;
    assert_eq!(observer.repository::<E>().fetch_all().await.unwrap(), before);
    transaction.rollback().await.unwrap();
    assert_eq!(database.repository::<E>().fetch_all().await.unwrap(), before);

    let added = writes(database, &add, inserted_data, &changed, patch, removed.id).await;
    let updated = changed.id;
    let mut survivors = [changed, added];

    survivors.sort_by(|left, right| key(left).cmp(key(right)));
    expected.extend(survivors);
    let rows = RepositoryRows {
        records: expected,
        deleted: removed.id,
        updated,
    };

    read_across_connections::<E, E>(database, &rows.records, rows.deleted, rows.updated).await;

    rows
}

async fn check_insert<E: Entity + Debug + Eq, D: Debug + Eq>(
    connection: &mut (impl Connection + Repository<E>),
    (new, expected): &(E::New, D),
    inserted_data: fn(&E) -> D,
) -> Record<E>
where
    E::Id: Copy + Debug + Eq,
{
    let inserted = connection.insert(new).await.unwrap();
    let stored = connection.fetch_by_id(inserted.id).await.unwrap();

    assert_eq!(&inserted_data(&inserted.data), expected, "{}", type_name::<E>());
    assert_eq!(&inserted_data(&stored.data), expected, "{}", type_name::<E>());
    assert_eq!(stored, inserted);

    inserted
}

async fn writes<E: Entity + Debug + Eq, D: Debug + Eq>(
    connection: &mut (impl Connection + Repository<E>),
    new: &(E::New, D),
    inserted_data: fn(&E) -> D,
    expected: &Record<E>,
    patch: fn() -> E::Patch,
    remove: E::Id,
) -> Record<E>
where
    E::Id: Copy + Debug + Eq,
{
    let added = check_insert(connection, new, inserted_data).await;
    let updated = connection.update(expected.id, patch()).await.unwrap();

    assert_eq!(&updated, expected);
    assert_eq!(connection.fetch_by_id(updated.id).await.unwrap(), updated);

    connection.delete(remove).await.unwrap();
    assert!(matches!(connection.fetch_by_id(remove).await, Err(Error::NotFound)));
    assert!(matches!(connection.delete(remove).await, Err(Error::NotFound)));
    assert!(matches!(connection.update(remove, patch()).await, Err(Error::NotFound)));

    added
}

async fn expanded<E>(
    database: &mut Database,
    RepositoryRows {
        records,
        deleted,
        updated,
    }: RepositoryRows<E>,
) where
    E: Expandable + Clone + Debug + Eq + Send,
    E::Metadata: Clone + Debug + Eq + Send,
    E::Id: Copy + Debug + Eq + Send,
    Database: ReadOnlyRepository<Expanded<E>>,
    for<'a> Transaction<'a>: ReadOnlyRepository<Expanded<E>> + Repository<E>,
{
    let mut expected = Vec::with_capacity(records.len());

    for record in records {
        let row = database
            .repository::<Expanded<E>>()
            .fetch_by_id(record.id)
            .await
            .unwrap();

        assert_eq!(row.id, record.id);
        assert_eq!(row.entity, record.data);
        expected.push(row);
    }

    read_across_connections::<Expanded<E>, E>(database, &expected, deleted, updated).await;
}

async fn read_across_connections<T, E>(
    database: &mut Database,
    expected: &[Record<T>],
    missing: T::Id,
    delete_in_transaction: T::Id,
) where
    T: Identity + Clone + Debug + Eq + Send,
    T::Id: Copy + Debug + Eq + Send,
    E: Entity<Id = T::Id>,
    Database: ReadOnlyRepository<T>,
    for<'a> Transaction<'a>: ReadOnlyRepository<T> + Repository<E>,
{
    check_reads(database, expected, missing).await;

    let remaining: Vec<_> = expected
        .iter()
        .filter(|row| row.id != delete_in_transaction)
        .cloned()
        .collect();

    // A read routed through the pool would still see this row.
    for level in [IsolationLevel::RepeatableRead, IsolationLevel::Serializable] {
        let mut transaction = database.begin_with(level).await.unwrap();

        transaction
            .repository::<E>()
            .delete(delete_in_transaction)
            .await
            .unwrap();
        check_reads(&mut transaction, &remaining, delete_in_transaction).await;
        transaction.rollback().await.unwrap();
    }

    let mut transaction = database.begin().await.unwrap();
    let page = PageQuery::Page {
        limit: NonZeroUsize::MIN,
        offset: 0,
    };

    transaction
        .repository::<E>()
        .delete(delete_in_transaction)
        .await
        .unwrap();
    assert!(matches!(
        transaction.repository::<T>().fetch_page(page).await,
        Err(Error::IsolationLevel {
            required: IsolationLevel::RepeatableRead,
            actual: IsolationLevel::ReadCommitted,
        })
    ));
    assert_eq!(
        transaction
            .repository::<T>()
            .fetch_page(PageQuery::All)
            .await
            .unwrap()
            .records,
        remaining
    );
    transaction.rollback().await.unwrap();
}

async fn check_reads<T>(
    connection: &mut (impl Connection + ReadOnlyRepository<T>),
    expected: &[Record<T>],
    missing: T::Id,
) where
    T: Identity + Debug + Eq + Send,
    T::Id: Copy + Debug + Eq + Send,
    for<'a> Transaction<'a>: ReadOnlyRepository<T>,
{
    let model = type_name::<T>();
    let total = expected.len();
    let first = &expected[0];
    let last = &expected[total - 1];
    let requested = [last.id, missing, first.id, last.id];

    assert_eq!(connection.count().await.unwrap(), total, "{model}");
    assert_eq!(connection.fetch_all().await.unwrap(), expected, "{model}");
    assert_eq!(connection.find(Default::default()).await.unwrap(), expected, "{model}");
    assert_eq!(&connection.fetch_by_id(first.id).await.unwrap(), first);
    connection.ensure_exists(first.id).await.unwrap();

    let absent = connection.fetch_by_id(missing).await;

    assert!(
        matches!(absent, Err(Error::NotFound)),
        "{model} fetched a missing ID as {absent:?}"
    );
    assert!(
        matches!(connection.ensure_exists(missing).await, Err(Error::NotFound)),
        "{model}"
    );

    let found = connection.fetch_many(&requested).await.unwrap();

    let endpoints = if total == 1 { vec![first] } else { vec![first, last] };

    assert_eq!(found.iter().collect::<Vec<_>>(), endpoints, "{model}");
    assert!(connection.fetch_many(&[]).await.unwrap().is_empty());
    assert!(connection.fetch_many(&[missing]).await.unwrap().is_empty());

    let all = connection.fetch_page(PageQuery::All).await.unwrap();

    assert_eq!(all.records, expected);
    assert_eq!(all.total, total);
    assert_eq!(all.next, None);

    let limit = NonZeroUsize::MIN;

    for (offset, records, next) in [
        (0, &expected[..1], (total > 1).then_some(1)),
        (total - 1, &expected[total - 1..], None),
        (total, &expected[total..], None),
    ] {
        let scan = connection.fetch_scan(offset, limit).await.unwrap();
        let page = connection.fetch_page(PageQuery::Page { limit, offset }).await.unwrap();

        assert_eq!(scan, records, "{model}");
        assert_eq!(page.records, records, "{model}");
        assert_eq!(page.total, total);
        assert_eq!(page.next, next);
    }
}

async fn view<T: Eq + Debug, F: Clone>(database: &mut Database, all: &[T], filter: F, filtered: &[T])
where
    Database: View<T, Filter = F>,
    for<'a> Transaction<'a>: View<T, Filter = F>,
{
    assert_eq!(database.view::<T>().fetch_all().await.unwrap(), all);
    assert_eq!(database.view::<T>().find(filter.clone()).await.unwrap(), filtered);

    let mut transaction = database.begin().await.unwrap();

    assert_eq!(transaction.view::<T>().fetch_all().await.unwrap(), all);
    assert_eq!(transaction.view::<T>().find(filter).await.unwrap(), filtered);
}

async fn singleton<T: Default + Debug + Eq, P>(
    connection: &mut (impl Connection + Singleton<T, Patch = P>),
    initial: &T,
    patch: P,
    expected: &T,
) {
    assert_eq!(connection.fetch().await.unwrap(), T::default());
    connection.insert_if_new(initial).await.unwrap();
    connection.insert_if_new(&T::default()).await.unwrap();
    assert_eq!(&connection.fetch().await.unwrap(), initial);
    assert_eq!(&connection.update(patch).await.unwrap(), expected);
    assert_eq!(&connection.fetch().await.unwrap(), expected);
}
