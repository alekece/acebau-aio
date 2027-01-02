//! Physical stock of catalogue references in one workshop and the movements that established it.

mod defect;
mod movement;
mod overview;
mod trend;

use std::num::NonZeroUsize;

use acebau_unit::{Mass, Price, Scalar, WideScalar};
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use sqlx::{AssertSqlSafe, FromRow, Row, postgres::PgRow};
use time::OffsetDateTime;

use self::movement::Movement;
pub use self::{
    defect::{
        DefectAction, DefectDescription, DefectEdit, DefectOrder, DefectPage, DefectSeverity, NewStockDefect,
        StockDefect, StockDefectFilter, StockDefectId, StockDefectPage, StockDefectPatch, StockDefectRecord,
    },
    movement::{BatchOperation, MovementMode, StockBatch, StockEffect, StockError, StockLine, StockPreview},
    overview::{IdleFilament, OverviewFilter, PurchaseOrder, StockOverview, StockPurchase},
    trend::{StockDay, StockPeriod, StockTrend},
};
use crate::{
    Connection, Error, Executor, Handle, Identity, IsolationLevel, Page, ReadOnlyRepository, Record, SqlCompat,
    Transaction, View,
    handle::AsRepository,
    models::{Environment, EnvironmentId, FilamentId, FileId, Material, MaterialId, MaterialUnit, ProductVariantId},
    types::{NonBlank, NonNegative, Shade, Sku},
};

pub type StockMovementRecord = Record<StockMovement>;
pub type StockMovementPage = Page<StockMovementRecord>;

pub type HistoryPage = StockPage<MovementOrder>;

const STOCK_PAGE_LIMIT: usize = 20;

/// What identifies one quantity of stock.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, sqlx::Type)]
#[sqlx(type_name = "stock_kind", rename_all = "snake_case")]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "snake_case"))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema), schema(rename_all = "snake_case"))]
pub enum StockKind {
    Filament,
    Material,
    PrintedPiece,
    ProductVariant,
}

/// A catalogue identifier, paired with a filament only for a printed piece version.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, sqlx::Type)]
#[sqlx(type_name = "stock_reference")]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct StockReference {
    kind: StockKind,
    /// The filament, material, printed piece version or finished variant identifier.
    id: i64,
    #[cfg_attr(feature = "utoipa", schema(required = true))]
    filament_id: Option<FilamentId>,
}

#[cfg(feature = "serde")]
impl<'de> Deserialize<'de> for StockReference {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Reference {
            kind: StockKind,
            id: i64,
            filament_id: Option<FilamentId>,
        }

        let reference = Reference::deserialize(deserializer)?;

        Self::new(reference.kind, reference.id, reference.filament_id).map_err(serde::de::Error::custom)
    }
}

impl StockReference {
    /// An omitted filter selects all references. A partial identity fails with [Error::InvalidValue].
    pub fn filter(
        kind: Option<StockKind>,
        id: Option<i64>,
        filament_id: Option<FilamentId>,
    ) -> Result<Option<Self>, Error> {
        match (kind, id, filament_id) {
            (None, None, None) => Ok(None),
            (Some(kind), Some(id), filament_id) => Self::new(kind, id, filament_id).map(Some),
            _ => Err(Error::InvalidValue(
                "a stock reference needs its kind and identifier".into(),
            )),
        }
    }

    /// Fails with [Error::InvalidValue] when a piece lacks its filament or another kind names one.
    pub fn new(kind: StockKind, id: i64, filament_id: Option<FilamentId>) -> Result<Self, Error> {
        if (kind == StockKind::PrintedPiece) != filament_id.is_some() {
            return Err(Error::InvalidValue("only printed pieces need a filament".into()));
        }

        Ok(Self { kind, id, filament_id })
    }

    async fn lock_unit(self, transaction: &mut Transaction<'_>) -> Result<(), Error> {
        if self.kind == StockKind::Material {
            transaction.repository::<Material>().lock(MaterialId(self.id)).await?;
        }

        Ok(())
    }

    fn reorder(self, available: &WideScalar) -> bool {
        match self.kind {
            StockKind::Filament => available <= &WideScalar::from(Scalar::from_number(1000)),
            StockKind::Material => available == &WideScalar::default(),
            StockKind::PrintedPiece | StockKind::ProductVariant => false,
        }
    }
}

/// A count may use kilograms for a reference kept in grams.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Deserialize), serde(rename_all = "lowercase"))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema), schema(rename_all = "lowercase"))]
pub enum CountUnit {
    Gram,
    Kilogram,
    Metre,
    Piece,
}

impl CountUnit {
    fn convert(self, quantity: NonNegative<Scalar>, unit: MaterialUnit) -> Result<NonNegative<Scalar>, Error> {
        match (self, unit) {
            (CountUnit::Gram, MaterialUnit::Gram)
            | (CountUnit::Metre, MaterialUnit::Metre)
            | (CountUnit::Piece, MaterialUnit::Piece) => Ok(quantity),
            (CountUnit::Kilogram, MaterialUnit::Gram) => {
                let mass = Mass::from_kilograms(quantity.value())
                    .canonicalize()
                    .map_err(|error| Error::InvalidValue(Box::new(error)))?;

                Ok(NonNegative::new(Scalar::from_number(mass.value()))?)
            }
            _ => Err(Error::InvalidValue(
                "the quantity must match the reference's unit".into(),
            )),
        }
    }
}

/// The physical quantity present, including zero.
#[derive(Debug)]
#[cfg_attr(feature = "serde", derive(Deserialize), serde(deny_unknown_fields))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct StockCount {
    pub quantity: NonNegative<Scalar>,
    pub unit: CountUnit,
    pub note: Option<NonBlank>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, sqlx::Type)]
#[sqlx(transparent)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct StockMovementId(pub i64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, sqlx::Type)]
#[sqlx(type_name = "stock_operation", rename_all = "snake_case")]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "snake_case"))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema), schema(rename_all = "snake_case"))]
pub enum StockOperation {
    Count,
    Receipt,
    Withdraw,
    Reserve,
    Release,
    Transfer,
    Reset,
    DefectReported,
    DefectUpdated,
    DefectRemoved,
    Sale,
}

/// The physical variation and balance in the reference's unit at the time.
#[derive(Debug)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct StockChange {
    /// Unknown before the first count.
    #[cfg_attr(feature = "utoipa", schema(required = true))]
    pub change: Option<WideScalar>,
    pub balance: WideScalar,
}

impl FromRow<'_, PgRow> for StockChange {
    fn from_row(row: &PgRow) -> Result<Self, sqlx::Error> {
        let previous: Option<WideScalar> = row.try_get("prior")?;
        let balance: WideScalar = row.try_get("physical")?;
        let change = previous.map(|before| &balance - &before);

        Ok(Self { change, balance })
    }
}

/// A dated movement keeps its own description through catalogue changes and deletion.
#[derive(Debug, FromRow)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct StockMovement {
    #[cfg_attr(feature = "serde", serde(serialize_with = "time::serde::rfc3339::serialize"))]
    pub occurred_at: OffsetDateTime,
    pub environment_id: EnvironmentId,
    pub environment_name: NonBlank,
    pub reference: StockReference,
    pub operation: StockOperation,
    /// The affected unit for defect reports, edits, removals and sales. Its description is in the note.
    #[cfg_attr(feature = "utoipa", schema(required = true))]
    pub defect_id: Option<StockDefectId>,
    #[cfg_attr(feature = "utoipa", schema(required = true))]
    pub severity: Option<DefectSeverity>,
    /// The quantity counted or moved in the reference's unit.
    #[sqlx(rename = "amount")]
    pub quantity: NonNegative<Scalar>,
    /// The actual cost of the lot received, in euros.
    #[cfg_attr(feature = "utoipa", schema(required = true))]
    pub lot_cost: Option<NonNegative<Price>>,
    /// For a transfer, the destination on departure and the source on arrival.
    #[cfg_attr(feature = "utoipa", schema(required = true))]
    pub other_environment_name: Option<NonBlank>,
    pub name: NonBlank,
    #[cfg_attr(feature = "utoipa", schema(required = true))]
    pub sku: Option<Sku>,
    pub unit: MaterialUnit,
    #[cfg_attr(feature = "utoipa", schema(required = true))]
    pub note: Option<NonBlank>,
    #[sqlx(flatten)]
    #[cfg_attr(feature = "serde", serde(flatten))]
    pub quantities: StockChange,
}

impl Identity for StockMovement {
    type Id = StockMovementId;
    const TABLE: &'static str = "stock_movement_history";
    const ORDER_BY: &'static str = "id DESC";
}

#[derive(Debug, Clone, Copy)]
#[cfg_attr(feature = "serde", derive(Deserialize), serde(rename_all = "lowercase"))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema), schema(rename_all = "lowercase"))]
pub enum MovementOrder {
    Date,
    Name,
    Movement,
    Change,
    Balance,
}

/// A page of at most 20 stock records, sorted over the full selection.
#[derive(Clone, Copy)]
pub struct StockPage<Order> {
    pub offset: usize,
    pub limit: Option<NonZeroUsize>,
    pub sort: Option<Order>,
    pub descending: bool,
}

impl<Order> Default for StockPage<Order> {
    fn default() -> Self {
        Self {
            offset: 0,
            limit: None,
            sort: None,
            descending: false,
        }
    }
}

impl<Order> StockPage<Order> {
    fn size(&self) -> usize {
        self.limit
            .map_or(STOCK_PAGE_LIMIT, NonZeroUsize::get)
            .min(STOCK_PAGE_LIMIT)
    }
}

impl HistoryPage {
    fn order(&self) -> String {
        let column = match self.sort {
            None => return StockMovement::ORDER_BY.into(),
            Some(MovementOrder::Date) => "occurred_at",
            Some(MovementOrder::Name) => "name",
            Some(MovementOrder::Movement) => "(operation, coalesce(note, ''))",
            Some(MovementOrder::Change) => "(balance - previous)",
            Some(MovementOrder::Balance) => "balance",
        };

        let direction = if self.descending { "DESC" } else { "ASC" };

        format!("{column} {direction}, id DESC")
    }
}

#[derive(Default)]
pub struct StockMovementFilter {
    pub environment_id: Option<EnvironmentId>,
    pub reference: Option<StockReference>,
    pub operation: Option<StockOperation>,
    pub search: Option<NonBlank>,
    pub page: Option<HistoryPage>,
}

impl StockMovementFilter {
    const MATCH: &'static str = "WHERE ($1::bigint IS NULL OR environment_id = $1)
                                   AND ($2::stock_reference IS NOT DISTINCT FROM NULL OR reference = $2)
                                   AND ($3::stock_operation IS NULL OR operation = $3)
                                   AND ($4::text IS NULL OR strpos(
                                       lower(concat_ws(' ', name, sku, note, other_environment_name)), lower($4)) > 0)";
}

impl<C: Connection> Handle<'_, C, StockMovement, AsRepository> {
    /// Up to 20 movements and the total matching all filters, including deleted references.
    /// Fails with [Error::NotFound] for an unknown workshop or [Error::InvalidValue] when a choice is required.
    pub async fn history(mut self, mut filter: StockMovementFilter) -> Result<StockMovementPage, Error> {
        let mut transaction = self.begin_with(IsolationLevel::RepeatableRead).await?;
        let workshop = Workshop::resolve(&mut transaction, filter.environment_id).await?;

        filter.environment_id = Some(workshop.0.id);

        let history = transaction.repository::<StockMovement>().history_page(filter).await?;

        transaction.commit().await?;

        Ok(history)
    }
}

impl Handle<'_, Transaction<'_>, StockMovement, AsRepository> {
    async fn history_page(mut self, mut filter: StockMovementFilter) -> Result<StockMovementPage, Error> {
        let page = filter.page.unwrap_or_default();

        filter.page = Some(page);

        let count = sqlx::query_scalar(AssertSqlSafe(format!(
            "SELECT count(*) FROM {} {}",
            StockMovement::TABLE,
            StockMovementFilter::MATCH
        )))
        .bind(filter.environment_id)
        .bind(filter.reference)
        .bind(filter.operation)
        .bind(&filter.search)
        .fetch_one(self.executor())
        .await?;

        Ok(Page::new(
            self.find(filter).await?,
            page.offset,
            usize::from_sql(count)?,
        ))
    }
}

impl<C: Connection> ReadOnlyRepository<StockMovement> for C {
    type Filter = StockMovementFilter;

    async fn find(&mut self, filter: StockMovementFilter) -> Result<Vec<Record<StockMovement>>, Error> {
        let page = filter.page.unwrap_or_default();

        let query = format!(
            "SELECT * FROM {} {} ORDER BY {} LIMIT $5 OFFSET $6",
            StockMovement::TABLE,
            StockMovementFilter::MATCH,
            page.order()
        );

        Ok(sqlx::query_as(AssertSqlSafe(query))
            .bind(filter.environment_id)
            .bind(filter.reference)
            .bind(filter.operation)
            .bind(filter.search)
            .bind(filter.page.map(|page| page.size().to_sql()))
            .bind(page.offset.to_sql())
            .fetch_all(self.executor())
            .await?)
    }
}

/// Physical and available totals include only counted references. They are unknown when none have been counted.
#[derive(Debug, Default, Clone)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct StockFigures {
    #[cfg_attr(feature = "utoipa", schema(required = true))]
    pub physical: Option<WideScalar>,
    #[cfg_attr(feature = "utoipa", schema(required = true))]
    pub reserved: Option<WideScalar>,
    #[cfg_attr(feature = "utoipa", schema(required = true))]
    pub available: Option<WideScalar>,
    #[cfg_attr(feature = "utoipa", schema(required = true))]
    pub defects: Option<usize>,
    /// At least one counted supply has reached its purchase threshold.
    pub reorder: bool,
}

impl StockFigures {
    fn for_item(reference: StockReference, physical: WideScalar, reserved: WideScalar, defects: usize) -> Self {
        let protected = &reserved + &WideScalar::from(Scalar::from_number(defects.to_sql()));
        let available = &physical - &protected;

        Self {
            physical: Some(physical),
            reserved: Some(reserved),
            defects: (reference.kind == StockKind::ProductVariant).then_some(defects),
            reorder: reference.reorder(&available),
            available: Some(available),
        }
    }

    fn include(&mut self, item: &Self) {
        for (total, amount) in [
            (&mut self.physical, &item.physical),
            (&mut self.reserved, &item.reserved),
            (&mut self.available, &item.available),
        ] {
            if let Some(amount) = amount {
                *total = Some(&*total.get_or_insert_default() + amount);
            }
        }

        if let Some(defects) = item.defects {
            *self.defects.get_or_insert_default() += defects;
        }

        self.reorder |= item.reorder;
    }
}

/// One reference in a workshop, whether counted or not.
#[derive(Debug, Clone)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct StockItem {
    #[cfg_attr(feature = "serde", serde(flatten))]
    pub reference: StockReference,
    /// The full catalogue name.
    pub name: NonBlank,
    /// The distinguishing name within its range or product.
    pub label: NonBlank,
    #[cfg_attr(feature = "utoipa", schema(required = true))]
    pub sku: Option<Sku>,
    #[cfg_attr(feature = "utoipa", schema(required = true))]
    pub shade: Option<Shade>,
    #[cfg_attr(feature = "utoipa", schema(required = true))]
    pub photo_file_id: Option<FileId>,
    pub unit: MaterialUnit,
    #[cfg_attr(feature = "utoipa", schema(required = true))]
    pub bin: Option<NonBlank>,
    /// The last movement in this workshop, for confirming a reset.
    #[cfg_attr(feature = "utoipa", schema(required = true))]
    pub last_movement_id: Option<StockMovementId>,
    #[cfg_attr(feature = "serde", serde(flatten))]
    pub figures: StockFigures,
}

impl FromRow<'_, PgRow> for StockItem {
    fn from_row(row: &PgRow) -> Result<Self, sqlx::Error> {
        let reference = row.try_get("reference")?;

        Ok(Self {
            reference,
            name: row.try_get("name")?,
            label: row.try_get("label")?,
            sku: row.try_get("sku")?,
            shade: row.try_get("shade")?,
            photo_file_id: row.try_get("photo_file_id")?,
            unit: row.try_get("unit")?,
            bin: row.try_get("bin")?,
            last_movement_id: row.try_get("last_movement_id")?,
            figures: match row.try_get("physical")? {
                Some(physical) => StockFigures::for_item(
                    reference,
                    physical,
                    row.try_get("reserved")?,
                    usize::try_from(row.try_get::<i64, _>("defects")?)
                        .map_err(|error| sqlx::Error::Decode(Box::new(error)))?,
                ),
                None => StockFigures::default(),
            },
        })
    }
}

#[derive(FromRow)]
struct StockRow {
    group_key: String,
    group_name: NonBlank,
    #[sqlx(flatten)]
    item: StockItem,
}

#[derive(Default)]
struct StockFilter {
    environment_id: Option<EnvironmentId>,
    kind: Option<StockKind>,
    reference: Option<StockReference>,
    group_by_piece: bool,
}

impl<C: Connection> View<StockRow> for C {
    type Filter = StockFilter;

    async fn find(&mut self, filter: StockFilter) -> Result<Vec<StockRow>, Error> {
        Ok(sqlx::query_as(include_str!("../../sql/stock.sql"))
            .bind(filter.environment_id)
            .bind(filter.kind)
            .bind(filter.reference)
            .bind(filter.group_by_piece)
            .fetch_all(self.executor())
            .await?)
    }
}

/// A filament range, a product, or an individual material or printed piece.
#[derive(Debug)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct StockGroup {
    pub key: String,
    pub name: NonBlank,
    pub total: usize,
    pub uncounted: usize,
    #[cfg_attr(feature = "serde", serde(flatten))]
    pub figures: StockFigures,
    pub items: Vec<StockItem>,
}

/// One workshop list. Both counts refer to individual references.
#[derive(Debug)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct StockList {
    pub environment_id: EnvironmentId,
    pub total: usize,
    pub uncounted: usize,
    pub groups: Vec<StockGroup>,
}

/// The chosen workshop, implicit when there is exactly one.
pub struct Workshop(Record<Environment>);

impl Workshop {
    /// Fails with [Error::NotFound] for an unknown workshop or [Error::InvalidValue] when a choice is required.
    pub async fn resolve(database: &mut impl Connection, id: Option<EnvironmentId>) -> Result<Self, Error> {
        let environments = database.repository::<Environment>();

        match id {
            Some(id) => Ok(Self(environments.fetch_by_id(id).await?)),
            None => {
                let [workshop] = environments
                    .fetch_all()
                    .await?
                    .try_into()
                    .map_err(|_| Error::InvalidValue("choose an environment for stock".into()))?;

                Ok(Self(workshop))
            }
        }
    }

    async fn item(&self, transaction: &mut Transaction<'_>, reference: StockReference) -> Result<StockItem, Error> {
        let rows = transaction
            .view::<StockRow>()
            .find(StockFilter {
                environment_id: Some(self.0.id),
                reference: Some(reference),
                ..StockFilter::default()
            })
            .await?;

        Ok(rows.into_iter().next().ok_or(Error::NotFound)?.item)
    }

    /// The references of this kind and their grouped balances.
    pub async fn list(
        &self,
        database: &mut impl Connection,
        kind: StockKind,
        group_by_piece: bool,
    ) -> Result<StockList, Error> {
        let rows = database
            .view::<StockRow>()
            .find(StockFilter {
                environment_id: Some(self.0.id),
                kind: Some(kind),
                reference: None,
                group_by_piece,
            })
            .await?;

        let mut list = StockList {
            environment_id: self.0.id,
            total: rows.len(),
            uncounted: 0,
            groups: Vec::new(),
        };

        for row in rows {
            let group = match list.groups.last_mut() {
                Some(group) if group.key == row.group_key => group,
                _ => list.groups.push_mut(StockGroup {
                    key: row.group_key,
                    name: row.group_name,
                    total: 0,
                    uncounted: 0,
                    figures: StockFigures::default(),
                    items: Vec::new(),
                }),
            };

            group.figures.include(&row.item.figures);
            group.total += 1;

            if row.item.figures.physical.is_none() {
                group.uncounted += 1;
                list.uncounted += 1;
            }

            group.items.push(row.item);
        }

        Ok(list)
    }
}

/// A reference's current balance and up to 20 of its latest movements, newest first.
#[derive(Debug)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct StockDetail {
    pub environment_id: EnvironmentId,
    pub item: StockItem,
    pub history: StockMovementPage,
    /// The first 20 affected units still present, empty for other kinds of stock.
    pub defects: StockDefectPage,
}

pub enum StockEdit {
    Count(StockCount),
    Bin(Option<NonBlank>),
}

impl StockDetail {
    /// Reads the reference, after applying any edit in the same transaction. Fails with [Error::NotFound]
    /// for an unknown reference or environment and [Error::InvalidValue] for a missing workshop choice,
    /// a fractional piece or a count in an incompatible unit. A count below the protected stock
    /// fails with [StockError::Protected].
    pub async fn apply(
        database: &mut impl Connection,
        environment_id: Option<EnvironmentId>,
        reference: StockReference,
        edit: Option<StockEdit>,
    ) -> Result<Self, Error> {
        let mut transaction = database.begin_with(IsolationLevel::RepeatableRead).await?;
        let workshop = Workshop::resolve(&mut transaction, environment_id).await?;

        if edit.is_some() {
            reference.lock_unit(&mut transaction).await?;
        }

        let mut item = workshop.item(&mut transaction, reference).await?;

        if let Some(edit) = edit {
            item.apply(&mut transaction, &workshop, edit).await?;
        }

        Self::finish(transaction, &workshop, item).await
    }

    async fn finish(mut transaction: Transaction<'_>, workshop: &Workshop, item: StockItem) -> Result<Self, Error> {
        let history = transaction
            .repository::<StockMovement>()
            .history_page(StockMovementFilter {
                environment_id: Some(workshop.0.id),
                reference: Some(item.reference),
                ..StockMovementFilter::default()
            })
            .await?;

        let defects = if item.figures.defects.is_some_and(|total| total > 0) {
            workshop
                .defects(
                    &mut transaction,
                    None,
                    Some(ProductVariantId(item.reference.id)),
                    DefectPage::default(),
                )
                .await?
        } else {
            Page::new(Vec::new(), 0, 0)
        };

        transaction.commit().await?;

        Ok(Self {
            environment_id: workshop.0.id,
            item,
            history,
            defects,
        })
    }
}

impl StockItem {
    async fn apply(
        &mut self,
        transaction: &mut Transaction<'_>,
        workshop: &Workshop,
        edit: StockEdit,
    ) -> Result<(), Error> {
        match edit {
            StockEdit::Bin(bin) => {
                sqlx::query(
                    "INSERT INTO stock_balances (environment_id, reference, unit, bin) VALUES ($1, $2, $3, $4)
                     ON CONFLICT (environment_id, reference) DO UPDATE SET bin = excluded.bin",
                )
                .bind(workshop.0.id)
                .bind(self.reference)
                .bind(self.unit)
                .bind(&bin)
                .execute(transaction.executor())
                .await?;

                self.bin = bin;
            }
            StockEdit::Count(count) => {
                let quantity = count.unit.convert(count.quantity, self.unit)?;
                let movement = Movement::count(workshop, quantity, count.note.as_ref());

                self.move_stock(transaction, MovementMode::Record, movement).await?;
            }
        }

        Ok(())
    }
}
