//! Shared database contract checks and reusable test fixtures.
//!
//! Register each check in the owning model or view's `tests` module. Repository fixtures supply three inputs
//! with their expected persisted data, a projection for that data, a patch, its expected effect, and the natural
//! sort key. The first record is deleted, the second is patched, and the third inserted. The second must also
//! be deletable after those writes without changing the expanded metadata of the remaining rows. Any seeded
//! rows must sort before the two survivors. Choose values whose natural order differs from insertion order.
//!
//! Call `assert_expanded_repository_contract` for every expanded representation, `assert_view_contract`
//! for every view, `assert_summary_contract` for every view with a summary,
//! `assert_singleton_contract` for every singleton, `assert_deletion_impact_contract` for every
//! repository that lists its deletion impact, and `assert_replacement_contract` for every repository that implements
//! `replace`. To audit omissions, compare these calls against
//! `rg '^impl.*(Repository|View|Singleton)<|fn (deletion_impact|replace)\b' crates/database/src/{models,views}`.

use std::{any::type_name, fmt::Debug, num::NonZeroUsize};

use acebau_storage::StorageKey;
use acebau_unit::{DataSize, Decimal, Price, PricePerEnergy, PricePerTime, Scalar, Time};
use time::OffsetDateTime;

use crate::{
    Connection, Database, DeletionImpact, Effect, Entity, Error, Executor, Expandable, Expanded, Identity,
    IsolationLevel, Item, ItemKind, PageQuery, Parent, ReadOnlyRepository, Record, ReferenceField, ReplacementError,
    Repository, Singleton, SummarizedView, Transaction, Validated, View,
    models::{
        Environment, EnvironmentId, Filament, File, MaterialId, NewFilament, NewPrintedPiece, NewProduct,
        NewProductVariant, NewProductVersion, NewProductVersionOption, NewReferential, NewReferentialEntry, Offer,
        OfferId, OfferItem, PrintedPiece, Product, ProductVariant, ProductVariantValue, ProductVersion,
        ProductVersionOption, Referential, ReferentialEntry, ReferentialEntryId, ReferentialEntryRef, ReferentialShape,
        SupplierId,
    },
    types::{FileName, NonBlank, NonNegative, Percentage, Positive, Shade, Sku},
};

pub(crate) struct RepositoryRows<E: Entity> {
    records: Vec<Record<E>>,
    deleted: E::Id,
    updated: E::Id,
}

pub(crate) async fn assert_repository_contract<E: Entity + Clone + Debug + Eq + Send, K: Ord, D: Debug + Eq>(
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
    for<'t> Transaction<'t>: Repository<E>,
{
    let added = check_insert(connection, new, inserted_data).await;
    let updated = connection.patch(expected.id, patch()).await.unwrap();

    assert_eq!(&updated, expected);
    assert_eq!(connection.fetch_by_id(updated.id).await.unwrap(), updated);

    connection.delete(remove).await.unwrap();
    assert!(matches!(connection.fetch_by_id(remove).await, Err(Error::NotFound)));
    assert!(matches!(connection.delete(remove).await, Err(Error::NotFound)));
    assert!(matches!(connection.patch(remove, patch()).await, Err(Error::NotFound)));

    added
}

pub(crate) async fn assert_expanded_repository_contract<E>(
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
            .repository::<E>()
            .expand()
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

pub(crate) async fn assert_view_contract<T: Eq + Debug, F: Clone>(
    database: &mut Database,
    all: &[T],
    filter: F,
    filtered: &[T],
) where
    Database: View<T, Filter = F>,
    for<'a> Transaction<'a>: View<T, Filter = F>,
{
    assert_eq!(database.view::<T>().fetch_all().await.unwrap(), all);
    assert_eq!(database.view::<T>().find(filter.clone()).await.unwrap(), filtered);

    let mut transaction = database.begin().await.unwrap();

    assert_eq!(transaction.view::<T>().fetch_all().await.unwrap(), all);
    assert_eq!(transaction.view::<T>().find(filter).await.unwrap(), filtered);
}

pub(crate) async fn assert_summary_contract<T: Eq + Debug, F: Clone, S: Eq + Debug>(
    database: &mut Database,
    filter: F,
    expected_rows: &[T],
    expected: S,
) where
    Database: SummarizedView<T, Filter = F, Summary = S>,
    for<'a> Transaction<'a>: SummarizedView<T, Filter = F, Summary = S>,
{
    let rows = database.view::<T>().find(filter.clone()).await.unwrap();
    let selection = database.view::<T>().find_with_summary(filter.clone()).await.unwrap();

    assert_eq!(rows, expected_rows);
    assert_eq!(selection.rows, rows);
    assert_eq!(selection.summary, expected);

    let mut snapshot = database.begin_with(IsolationLevel::RepeatableRead).await.unwrap();
    let nested = snapshot.view::<T>().find_with_summary(filter.clone()).await.unwrap();

    assert_eq!(nested, selection);

    snapshot.commit().await.unwrap();

    let mut transaction = database.begin().await.unwrap();

    assert!(matches!(
        transaction.view::<T>().find_with_summary(filter).await,
        Err(Error::IsolationLevel { .. })
    ));
}

pub(crate) async fn assert_singleton_contract<T: Default + Debug + Eq, P>(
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

/// Checks that deleting `id` touches the `expected` items, read in a repeatable-read snapshot only, that `untouched`,
/// when given, touches none, and that the deletion deletes every item it says it deletes, with what each takes, and
/// keeps the items it clears; when some items require a replacement, that the deletion is refused naming them and
/// touches nothing.
pub(crate) async fn assert_deletion_impact_contract<E>(
    database: &mut Database,
    untouched: Option<E::Id>,
    id: E::Id,
    expected: &[DeletionImpact],
) where
    E: Entity,
    E::Id: Copy + Debug + Send,
    Database: Repository<E>,
    for<'a> Transaction<'a>: Repository<E>,
{
    if let Some(untouched) = untouched {
        assert_eq!(database.repository::<E>().deletion_impact(untouched).await.unwrap(), []);
    }

    assert_eq!(database.repository::<E>().deletion_impact(id).await.unwrap(), expected);

    let mut transaction = database.begin().await.unwrap();

    assert!(matches!(
        transaction.repository::<E>().deletion_impact(id).await,
        Err(Error::IsolationLevel { .. })
    ));
    transaction.rollback().await.unwrap();

    let mut transaction = database.begin_with(IsolationLevel::RepeatableRead).await.unwrap();

    assert_eq!(
        transaction.repository::<E>().deletion_impact(id).await.unwrap(),
        expected
    );
    transaction.rollback().await.unwrap();

    let required: Vec<Item> = expected
        .iter()
        .filter(|impact| impact.effect == Effect::ReplacementRequired)
        .map(|impact| Item {
            kind: impact.kind,
            id: impact.id,
            label: impact.label.clone(),
            parents: impact.parents.clone(),
        })
        .collect();

    if !required.is_empty() {
        let error = database.repository::<E>().delete(id).await.unwrap_err();

        assert!(
            matches!(&error, Error::Replacement(ReplacementError::Required(items)) if *items == required),
            "deleting {} without a replacement names the items needing one: {error:?}",
            type_name::<E>()
        );
        assert_eq!(database.repository::<E>().deletion_impact(id).await.unwrap(), expected);

        return;
    }

    database.repository::<E>().delete(id).await.unwrap();

    assert!(matches!(
        database.repository::<E>().deletion_impact(id).await,
        Err(Error::NotFound)
    ));

    for impact in expected {
        let kept = impact.effect == Effect::Cleared;

        for (kind, item_id) in impact.items() {
            assert_eq!(
                item_exists(database, kind, item_id).await,
                kept,
                "{kind:?} {item_id} is {} by deleting {}",
                if kept { "kept" } else { "deleted" },
                type_name::<E>()
            );
        }
    }
}

/// Checks that deleting `id` refuses itself and `unknown` as its replacement and that deleting `unknown` fails as not
/// found, then that deleting `id` replaced by `replacement_id` keeps every touched item naming a field, now touched by
/// deleting the replacement, deletes the others with what they take, and deletes `id`.
pub(crate) async fn assert_replacement_contract<E>(
    database: &mut Database,
    id: E::Id,
    replacement_id: E::Id,
    unknown: E::Id,
) where
    E: Entity,
    E::Id: Copy + Debug + PartialEq + Send,
    Database: Repository<E>,
    for<'a> Transaction<'a>: Repository<E>,
{
    let impacts = database.repository::<E>().deletion_impact(id).await.unwrap();

    for refused in [id, unknown] {
        let error = database.repository::<E>().replace(id, refused).await.unwrap_err();

        assert!(
            matches!(&error, Error::Replacement(ReplacementError::Unknown)),
            "{refused:?} cannot replace {id:?}: {error:?}"
        );
    }

    assert!(matches!(
        database.repository::<E>().replace(unknown, replacement_id).await,
        Err(Error::NotFound)
    ));
    assert_eq!(database.repository::<E>().deletion_impact(id).await.unwrap(), impacts);

    database.repository::<E>().replace(id, replacement_id).await.unwrap();

    assert!(matches!(
        database.repository::<E>().deletion_impact(id).await,
        Err(Error::NotFound)
    ));

    let replacement_impacts = database
        .repository::<E>()
        .deletion_impact(replacement_id)
        .await
        .unwrap();

    for impact in &impacts {
        let moved = impact.field.is_some();

        assert_eq!(
            replacement_impacts
                .iter()
                .any(|kept| (kept.kind, kept.id) == (impact.kind, impact.id)),
            moved,
            "{:?} {} moves to the replacement only when it names a field",
            impact.kind,
            impact.id
        );

        for (kind, item_id) in impact.items() {
            assert_eq!(item_exists(database, kind, item_id).await, moved, "{kind:?} {item_id}");
        }
    }
}

/// Whether the item `id` of the kind `kind` exists.
async fn item_exists(database: &mut Database, kind: ItemKind, id: i64) -> bool {
    let query = match kind {
        ItemKind::Filament => "SELECT EXISTS (SELECT FROM filaments WHERE id = $1)",
        ItemKind::Invoice => "SELECT EXISTS (SELECT FROM invoices WHERE id = $1)",
        ItemKind::Receipt => "SELECT EXISTS (SELECT FROM receipts WHERE id = $1)",
        ItemKind::Purchase => "SELECT EXISTS (SELECT FROM purchases WHERE id = $1)",
        ItemKind::Machine => "SELECT EXISTS (SELECT FROM machines WHERE id = $1)",
        ItemKind::Material => "SELECT EXISTS (SELECT FROM materials WHERE id = $1)",
        ItemKind::Offer => "SELECT EXISTS (SELECT FROM offers WHERE id = $1)",
        ItemKind::PrintProfile => "SELECT EXISTS (SELECT FROM print_profiles WHERE id = $1)",
        ItemKind::PrintedPiece => "SELECT EXISTS (SELECT FROM printed_pieces WHERE id = $1)",
        ItemKind::PrintedPieceVersion => "SELECT EXISTS (SELECT FROM printed_piece_versions WHERE id = $1)",
        ItemKind::Product => "SELECT EXISTS (SELECT FROM products WHERE id = $1)",
        ItemKind::ProductVariant => "SELECT EXISTS (SELECT FROM product_variants WHERE id = $1)",
        ItemKind::ProductVersion => "SELECT EXISTS (SELECT FROM product_versions WHERE id = $1)",
        ItemKind::ProductVersionFile => "SELECT EXISTS (SELECT FROM product_version_files WHERE id = $1)",
        ItemKind::ProductVersionOption => "SELECT EXISTS (SELECT FROM product_version_options WHERE id = $1)",
        ItemKind::RecipeLine => "SELECT EXISTS (SELECT FROM recipe_lines WHERE id = $1)",
        ItemKind::Referential => "SELECT EXISTS (SELECT FROM referentials WHERE id = $1)",
        ItemKind::ReferentialEntry => "SELECT EXISTS (SELECT FROM referential_entries WHERE id = $1)",
    };

    sqlx::query_scalar(query)
        .bind(id)
        .fetch_one(database.executor())
        .await
        .unwrap()
}

impl DeletionImpact {
    /// The kinds and identifiers of the touched item and of the items it takes.
    fn items(&self) -> impl Iterator<Item = (ItemKind, i64)> + '_ {
        [(self.kind, self.id)]
            .into_iter()
            .chain(self.takes.iter().map(|taken| (taken.kind, taken.id)))
    }
}

/// An item a deletion deletes that takes nothing along, belonging to `parents`, outermost first.
pub(crate) fn touched(
    kind: ItemKind,
    id: i64,
    label: &str,
    parents: &[(ItemKind, i64)],
    field: Option<ReferenceField>,
) -> DeletionImpact {
    DeletionImpact {
        kind,
        id,
        label: label.to_owned(),
        effect: Effect::Deleted,
        field,
        parents: parents.iter().map(|&(kind, id)| Parent { kind, id }).collect(),
        takes: Vec::new(),
    }
}

/// An item a deletion keeps, its field `field` cleared, belonging to `parents`, outermost first.
pub(crate) fn cleared(
    kind: ItemKind,
    id: i64,
    label: &str,
    parents: &[(ItemKind, i64)],
    field: ReferenceField,
) -> DeletionImpact {
    DeletionImpact {
        effect: Effect::Cleared,
        ..touched(kind, id, label, parents, Some(field))
    }
}

pub(crate) fn name(text: &str) -> NonBlank {
    NonBlank::new(text).unwrap()
}

pub(crate) fn validated<E: Entity<Context = ()> + Clone>(entity: E) -> (Validated<E>, E) {
    (entity.clone().validate(&Default::default()).unwrap(), entity)
}

/// A file named `label` with its own storage key.
pub(crate) fn file(label: &str) -> File {
    File {
        protected: false,
        file_type: crate::models::FileType::File,
        extension: FileName::new(label).unwrap().extension(),
        content_hash: None,
        name: FileName::new(label).unwrap(),
        storage_key: StorageKey::generate(),
        size: DataSize::from_bytes(12),
        added_at: OffsetDateTime::UNIX_EPOCH,
    }
}

pub(crate) fn piece(reference: &str) -> NewPrintedPiece {
    NewPrintedPiece {
        reference: name(reference),
        description: None,
        file_id: None,
        copy_print_profiles_from: None,
    }
}

pub(crate) fn product(label: &str) -> NewProduct {
    NewProduct {
        category: ReferentialEntryRef::Name(name("Lamp")),
        collection: ReferentialEntryRef::Name(name("Orbit")),
        name: Some(name(label)),
    }
}

/// Stores an environment named `label`, with labour at 20 € an hour.
pub(crate) async fn store_environment(database: &mut Database, label: &str) -> EnvironmentId {
    let environment = Environment {
        name: name(label),
        electricity_price: NonNegative::new(PricePerEnergy::from_euros_per_kilowatt_hour(Decimal::ZERO)).unwrap(),
        usage: Percentage::new(Scalar::from_number(Decimal::ONE)).unwrap(),
        fixed_costs: None,
        labour_rate: NonNegative::new(PricePerTime::from_euros_per_hour(20)).unwrap(),
    };

    database
        .repository::<Environment>()
        .insert(&environment.validate(&Default::default()).unwrap())
        .await
        .unwrap()
        .id
}

/// A product's first version at 50 €, with an hour of labour, made in the environment `environment_id`.
pub(crate) fn first_version(environment_id: EnvironmentId) -> NewProductVersion {
    NewProductVersion {
        labour_time: Some(NonNegative::new(Time::from_hours(1)).unwrap()),
        environment_id: Some(environment_id),
        ..NewProductVersion::default()
    }
}

pub(crate) fn referential(label: &str) -> NewReferential {
    NewReferential {
        name: name(label),
        shape: ReferentialShape::Code,
    }
}

pub(crate) async fn store_filaments(database: &mut Database) -> Shade {
    let shade = Shade::new("#cccccc").unwrap();

    for (brand, colour) in [("Plastica", "Silver"), ("Extrudo", "Pearl")] {
        database
            .repository::<Filament>()
            .insert(&NewFilament {
                brand: name(brand),
                kind: ReferentialEntryRef::Name(name("PLA")),
                colour: name(colour),
                shade: shade.clone(),
                note: None,
            })
            .await
            .unwrap();
    }

    shade
}

/// An offer of the material 1 by the supplier 1 at `lot_price` € for `quantity_per_lot` of it.
pub(crate) fn offer(lot_price: Decimal, quantity_per_lot: Decimal) -> Offer {
    Offer {
        item: OfferItem::Material(MaterialId(1)),
        supplier_id: SupplierId(1),
        brand: None,
        link: None,
        lot_price: NonNegative::new(Price::from_euros(lot_price)).unwrap(),
        quantity_per_lot: Positive::new(Scalar::from_number(quantity_per_lot)).unwrap(),
        spools_per_pack: None,
    }
}

/// Stores the supplier 1, the material 1 counted in metres, then `offers` in their order.
pub(crate) async fn store_offers(database: &mut Database, offers: &[Offer]) -> Vec<OfferId> {
    store_offer_dependencies(database).await;

    let mut ids = Vec::new();

    for offer in offers {
        let validated = offer.clone().validate(&Default::default()).unwrap();

        ids.push(database.repository::<Offer>().insert(&validated).await.unwrap().id);
    }

    ids
}

pub(crate) async fn store_offer_dependencies(database: &mut Database) {
    sqlx::raw_sql(
        "INSERT INTO suppliers (name) VALUES ('Loft Depot'); \
         INSERT INTO materials (name, unit) VALUES ('Câble textile', 'metre')",
    )
    .execute(database.executor())
    .await
    .unwrap();
}

/// The identifiers of what [`store_catalogue`] stores.
pub(crate) struct Catalogue {
    pub(crate) product: i64,
    pub(crate) product_version: i64,
    pub(crate) product_variant: i64,
    pub(crate) printed_piece: i64,
    pub(crate) printed_piece_version: i64,
    pub(crate) machine: i64,
    pub(crate) print_profile: i64,
    pub(crate) material_offer: i64,
    pub(crate) filament_offer: i64,
    pub(crate) material_line: i64,
    pub(crate) piece_line: i64,
}

/// Stores a catalogue where the first of each pair of items is used and the second is not: the machine models 1, Bolt
/// Lab P200, and 2, A100; the materials 1, Câble textile in metres, and 2, Box by the piece; the filaments of
/// [`store_filaments`]; and the suppliers 1, Loft Depot, and 2, Allshop. The P200 has the machine Basil and the print
/// profile at a 0.4 mm nozzle of the first version of the piece DESK-FOOT. Loft Depot offers the material 1 and the
/// filament 1, and the variant DESK-A of the first version of the product Lamp Orbit Desk takes the material 1 and the
/// piece printed in the filament 1.
pub(crate) async fn store_catalogue(database: &mut Database) -> Catalogue {
    store_filaments(database).await;

    let environment_id = store_environment(database, "Atelier").await;
    let product = database.repository::<Product>().insert(&product("Desk")).await.unwrap();

    let version = database
        .repository::<ProductVersion>()
        .insert(&(product.id, first_version(environment_id)))
        .await
        .unwrap();

    let variant = database
        .repository::<ProductVariant>()
        .insert(&(
            version.id,
            NewProductVariant {
                values: Vec::new(),
                photo_file_id: None,
                price: None,
                length: None,
                width: None,
                height: None,
                weight: None,
                copy_recipe_from: None,
                sku: Some(Sku::new("DESK-A").unwrap()),
            },
        ))
        .await
        .unwrap();

    let piece = database
        .repository::<PrintedPiece>()
        .insert(&piece("DESK-FOOT"))
        .await
        .unwrap();

    let (machine, print_profile, material_offer, filament_offer, material_line, piece_line) = sqlx::query_as(
        "WITH models AS ( \
             INSERT INTO machine_models (brand, name, power_consumption, average_lifetime) \
             VALUES ('Bolt Lab', 'P200', 1, 1), ('Bolt Lab', 'A100', 1, 1) RETURNING id \
         ), machine AS ( \
             INSERT INTO machines (nickname, machine_model_id, environment_id, purchase_price, nozzle_diameter, \
             printed_time) SELECT 'Basil', min(id), $1, 0, 400, 0 FROM models RETURNING id \
         ), profile AS ( \
             INSERT INTO print_profiles (printed_piece_version_id, machine_model_id, nozzle_diameter, printing_time, \
             filament_mass, pieces_per_plate, quality) SELECT $3, min(id), 400, 1, 1, 1, 1 FROM models RETURNING id \
         ), suppliers AS ( \
             INSERT INTO suppliers (name) VALUES ('Loft Depot'), ('Allshop') RETURNING id \
         ), materials AS ( \
             INSERT INTO materials (name, unit) VALUES ('Câble textile', 'metre'), ('Box', 'piece') RETURNING id \
         ), material_offer AS ( \
             INSERT INTO offers (material_id, material_unit, supplier_id, lot_price, quantity_per_lot) \
             SELECT (SELECT min(id) FROM materials), 'metre', min(id), 10, 5 FROM suppliers RETURNING id \
         ), filament_offer AS ( \
             INSERT INTO offers (filament_id, supplier_id, lot_price, quantity_per_lot, spools_per_pack) \
             SELECT 1, min(id), 20, 1000, 5 FROM suppliers RETURNING id \
         ), material_line AS ( \
             INSERT INTO recipe_lines (product_variant_id, material_id, material_unit, quantity) \
             SELECT $2, min(id), 'metre', 1.5 FROM materials RETURNING id \
         ), piece_line AS ( \
             INSERT INTO recipe_lines (product_variant_id, printed_piece_id, printed_piece_version_id, filament_id, \
             count) VALUES ($2, $4, $3, 1, 2) RETURNING id \
         ) \
         SELECT machine.id, profile.id, material_offer.id, filament_offer.id, material_line.id, piece_line.id \
         FROM machine, profile, material_offer, filament_offer, material_line, piece_line",
    )
    .bind(environment_id)
    .bind(variant.id)
    .bind(piece.current_version_id)
    .bind(piece.id)
    .fetch_one(database.executor())
    .await
    .unwrap();

    Catalogue {
        product: product.id.0,
        product_version: version.id.0,
        product_variant: variant.id.0,
        printed_piece: piece.id.0,
        printed_piece_version: piece.current_version_id.0,
        machine,
        print_profile,
        material_offer,
        filament_offer,
        material_line,
        piece_line,
    }
}

/// The identifiers of what [`store_colours`] stores.
pub(crate) struct Colours {
    pub(crate) couleur: i64,
    /// Café, Blé, Noir and Lin.
    pub(crate) values: [ReferentialEntryId; 4],
    pub(crate) product: i64,
    pub(crate) product_version: i64,
    pub(crate) option: i64,
    /// FLOOR-CA, taking Café, and FLOOR-BL, taking Blé.
    pub(crate) variants: [i64; 2],
}

/// Stores the attribute Couleur with the values Café, Blé, Noir and Lin, and the product Lamp Orbit Floor whose first
/// version's option Couleur picks Café, Blé and Noir, with the variants FLOOR-CA and FLOOR-BL.
pub(crate) async fn store_colours(database: &mut Database) -> Colours {
    let environment_id = store_environment(database, "Annexe").await;

    let floor = database
        .repository::<Product>()
        .insert(&product("Floor"))
        .await
        .unwrap();

    let version = database
        .repository::<ProductVersion>()
        .insert(&(floor.id, first_version(environment_id)))
        .await
        .unwrap();

    let couleur = database
        .repository::<Referential>()
        .insert(&referential("Couleur"))
        .await
        .unwrap();

    let mut values = Vec::new();

    for label in ["Café", "Blé", "Noir", "Lin"] {
        let new = (
            couleur.id,
            NewReferentialEntry {
                name: name(label),
                code: None,
                shade: None,
            },
        );

        values.push(database.repository::<ReferentialEntry>().insert(&new).await.unwrap().id);
    }

    let values: [ReferentialEntryId; 4] = values.try_into().unwrap();

    let option = database
        .repository::<ProductVersionOption>()
        .insert(&(
            version.id,
            NewProductVersionOption {
                referential_id: couleur.id,
                name: None,
                value_ids: values[..3].to_vec(),
            },
        ))
        .await
        .unwrap();

    let mut variants = Vec::new();

    for (value_id, sku) in [(values[0], "FLOOR-CA"), (values[1], "FLOOR-BL")] {
        let new = NewProductVariant {
            values: vec![ProductVariantValue {
                option_id: option.id,
                value_id,
            }],
            photo_file_id: None,
            price: None,
            length: None,
            width: None,
            height: None,
            weight: None,
            copy_recipe_from: None,
            sku: Some(Sku::new(sku).unwrap()),
        };

        variants.push(
            database
                .repository::<ProductVariant>()
                .insert(&(version.id, new))
                .await
                .unwrap()
                .id
                .0,
        );
    }

    Colours {
        couleur: couleur.id.0,
        values,
        product: floor.id.0,
        product_version: version.id.0,
        option: option.id.0,
        variants: variants.try_into().unwrap(),
    }
}
