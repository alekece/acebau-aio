use sqlx::PgPool;

use super::*;
use crate::{
    Database,
    models::ProductId,
    testing::{name, store_colours, store_environment},
};

fn variant(id: i64) -> StockReference {
    StockReference::new(StockKind::ProductVariant, id, None).unwrap()
}

fn count(quantity: i32) -> StockEdit {
    StockEdit::Count(StockCount {
        quantity: NonNegative::new(Scalar::from_number(quantity)).unwrap(),
        unit: CountUnit::Piece,
        note: None,
    })
}

fn report(id: i64) -> DefectAction {
    DefectAction::Report(NewStockDefect {
        variant_id: ProductVariantId(id),
        description: name("Faint scratch").try_into().unwrap(),
        severity: DefectSeverity::Minor,
    })
}

#[sqlx::test(migrator = "crate::MIGRATOR")]
async fn filtered_pages_keep_the_workshop_snapshot_and_total_past_the_last_match(pool: PgPool) {
    let mut database = Database::from(pool);
    let colours = store_colours(&mut database).await;
    let [first, second] = colours.variants;

    for id in [first, second] {
        database
            .repository::<StockItem>()
            .detail(None, variant(id), Some(count(3)))
            .await
            .unwrap();
        database
            .repository::<StockDefect>()
            .apply(None, report(id))
            .await
            .unwrap();
    }

    let here = database.repository::<Environment>().workshop(None).await.unwrap().id;
    let there = store_environment(&mut database, "Loft").await;

    database
        .repository::<StockItem>()
        .detail(Some(there), variant(first), Some(count(1)))
        .await
        .unwrap();
    database
        .repository::<StockDefect>()
        .apply(Some(there), report(first))
        .await
        .unwrap();

    let defects = || StockDefectFilter {
        environment_id: Some(here),
        product_id: Some(ProductId(colours.product)),
        variant_id: Some(ProductVariantId(first)),
        page: Some(DefectPage {
            offset: 1,
            ..Default::default()
        }),
    };

    let history = || StockMovementFilter {
        environment_id: Some(here),
        reference: Some(variant(first)),
        operation: Some(StockOperation::DefectReported),
        search: Some(name("SCRATCH")),
        page: Some(HistoryPage {
            offset: 1,
            ..Default::default()
        }),
    };

    let mut writer = database.clone();
    let mut snapshot = database.begin_with(IsolationLevel::RepeatableRead).await.unwrap();

    let before = snapshot
        .repository::<StockItem>()
        .detail(Some(here), variant(first), None)
        .await
        .unwrap();

    assert_eq!(before.defects.total, 1);
    assert_eq!(before.history.total, 2);
    writer
        .repository::<StockDefect>()
        .apply(Some(here), report(first))
        .await
        .unwrap();

    let page = snapshot.repository::<StockDefect>().defects(defects()).await.unwrap();
    let movements = snapshot.repository::<StockMovement>().history(history()).await.unwrap();

    assert_eq!((page.records.len(), page.total, page.next), (0, 1, None));
    assert_eq!((movements.records.len(), movements.total, movements.next), (0, 1, None));
    snapshot.rollback().await.unwrap();

    let page = database.repository::<StockDefect>().defects(defects()).await.unwrap();
    let movements = database.repository::<StockMovement>().history(history()).await.unwrap();

    assert_eq!((page.records.len(), page.total, page.next), (1, 2, None));
    assert_eq!((movements.records.len(), movements.total, movements.next), (1, 2, None));
    assert_eq!(movements.records[0].defect_id, Some(before.defects.records[0].id));
    assert_ne!(page.records[0].id, before.defects.records[0].id);

    let other_product = StockDefectFilter {
        product_id: Some(ProductId(0)),
        page: None,
        ..defects()
    };

    let excluded = database
        .repository::<StockDefect>()
        .defects(other_product)
        .await
        .unwrap();

    assert_eq!((excluded.total, excluded.records.len()), (0, 0));
}

async fn assert_no_transfer(
    connection: &mut impl Connection,
    source: EnvironmentId,
    destination: EnvironmentId,
    reference: StockReference,
) {
    let before = connection
        .repository::<StockItem>()
        .detail(Some(source), reference, None)
        .await
        .unwrap();

    let receiving = connection
        .repository::<StockItem>()
        .detail(Some(destination), reference, None)
        .await
        .unwrap();

    assert_eq!(
        before.item.figures.available,
        Some(WideScalar::from(Scalar::from_number(4)))
    );
    assert_eq!(before.item.figures.physical, before.item.figures.available);
    assert_eq!(before.history.total, 1);
    assert_eq!(before.history.records[0].operation, StockOperation::Count);
    assert_eq!(receiving.item.figures.physical, None);
    assert_eq!(receiving.item.bin, None);
    assert_eq!(receiving.history.total, 0);
    assert_eq!(connection.repository::<StockDefect>().count().await.unwrap(), 0);
    assert_eq!(connection.repository::<StockMovement>().count().await.unwrap(), 1);
}

#[sqlx::test(migrator = "crate::MIGRATOR")]
async fn preview_failed_batch_and_outer_rollback_leave_neither_side_of_a_transfer(pool: PgPool) {
    let mut database = Database::from(pool);
    let [first, uncounted] = store_colours(&mut database).await.variants;
    let reference = variant(first);

    let counted = database
        .repository::<StockItem>()
        .detail(None, reference, Some(count(4)))
        .await
        .unwrap();

    let source = counted.environment_id;
    let destination = store_environment(&mut database, "Loft").await;
    let mut transaction = database.begin_with(IsolationLevel::RepeatableRead).await.unwrap();

    let line = |id| StockLine {
        reference: variant(id),
        quantity: NonNegative::new(Scalar::from_number(2)).unwrap(),
        unit: CountUnit::Piece,
        opening_count: Some(NonNegative::new(Scalar::from_number(1)).unwrap()),
        lot_cost: None,
        expected_movement_id: None,
    };

    let mut batch = StockBatch {
        operation: BatchOperation::Transfer,
        uncounted_only: false,
        destination_id: Some(destination),
        note: None,
        lines: vec![line(first)],
    };

    let preview = transaction
        .repository::<StockMovement>()
        .apply_batch(Some(source), &batch, MovementMode::Preview)
        .await
        .unwrap();

    let departed = Some(WideScalar::from(Scalar::from_number(2)));
    let arrived = Some(WideScalar::from(Scalar::from_number(3)));

    assert_eq!(preview.lines[0].after.physical, departed);
    assert_eq!(preview.lines[0].destination_after.as_ref().unwrap().physical, arrived);
    assert_no_transfer(&mut transaction, source, destination, reference).await;

    batch.lines.push(line(uncounted));

    let refused = transaction
        .repository::<StockMovement>()
        .apply_batch(Some(source), &batch, MovementMode::Record)
        .await;

    assert!(matches!(refused, Err(Error::Stock(StockError::Uncounted))));
    assert_no_transfer(&mut transaction, source, destination, reference).await;

    batch.lines.pop();
    transaction
        .repository::<StockMovement>()
        .apply_batch(Some(source), &batch, MovementMode::Record)
        .await
        .unwrap();

    let sent = transaction
        .repository::<StockItem>()
        .detail(Some(source), reference, None)
        .await
        .unwrap();

    assert_eq!(sent.item.figures.physical, departed);
    assert_eq!(sent.history.total, 2);
    assert_eq!(sent.history.records[0].operation, StockOperation::Transfer);

    let received = transaction
        .repository::<StockItem>()
        .detail(Some(destination), reference, Some(StockEdit::Bin(Some(name("Row C")))))
        .await
        .unwrap();

    assert_eq!(received.item.figures.physical, arrived);
    assert_eq!(received.history.total, 2);
    assert_eq!(received.history.records[0].operation, StockOperation::Transfer);
    assert_eq!(received.history.records[1].operation, StockOperation::Count);

    let affected = transaction
        .repository::<StockDefect>()
        .apply(Some(destination), report(first))
        .await
        .unwrap();

    assert_eq!(affected.defects.total, 1);
    assert_eq!(affected.history.total, 3);
    assert_eq!(
        affected.history.records[0].defect_id,
        Some(affected.defects.records[0].id)
    );
    assert_eq!(affected.item.bin, Some(name("Row C")));

    let list = transaction
        .view::<StockList>()
        .list(Some(destination), StockKind::ProductVariant, false)
        .await
        .unwrap();

    let trend = transaction
        .view::<StockTrend>()
        .trend(Some(destination), reference, StockPeriod::Week)
        .await
        .unwrap();

    assert_eq!(list.groups[0].figures.available, affected.item.figures.available);
    assert_eq!(list.groups[0].figures.defects, Some(1));
    assert_eq!(trend.days.last().unwrap().physical, arrived);
    transaction.rollback().await.unwrap();
    assert_no_transfer(&mut database, source, destination, reference).await;
}

#[sqlx::test(migrator = "crate::MIGRATOR")]
async fn a_read_committed_transaction_cannot_supply_a_workshop_snapshot(pool: PgPool) {
    let mut database = Database::from(pool);
    let mut transaction = database.begin().await.unwrap();

    let defects = transaction
        .repository::<StockDefect>()
        .defects(Default::default())
        .await;

    let history = transaction
        .repository::<StockMovement>()
        .history(Default::default())
        .await;

    assert!(matches!(defects, Err(Error::IsolationLevel { .. })));
    assert!(matches!(history, Err(Error::IsolationLevel { .. })));
}
