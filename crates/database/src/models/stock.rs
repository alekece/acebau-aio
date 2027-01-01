//! Physical stock of catalogue references in one workshop and the movements that established it.

use std::num::NonZeroUsize;

use acebau_unit::{Mass, Scalar, WideScalar};
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use sqlx::{AssertSqlSafe, FromRow, Row, postgres::PgRow};
use time::OffsetDateTime;

use crate::{
    Connection, Error, Executor, Identity, IsolationLevel, Page, ReadOnlyRepository, Record, SqlCompat, Transaction,
    View,
    models::{Environment, EnvironmentId, FilamentId, FileId, Material, MaterialId, MaterialUnit},
    types::{NonBlank, NonNegative, Shade, Sku},
};

pub type StockMovementRecord = Record<StockMovement>;
pub type StockMovementPage = Page<StockMovementRecord>;

const HISTORY_LIMIT: usize = 20;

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

    fn reorder(self, available: Scalar) -> bool {
        match self.kind {
            StockKind::Filament => Mass::from_grams(available.value()) <= Mass::from_kilograms(1),
            StockKind::Material => available == Scalar::default(),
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

/// The physical quantity present, including zero.
#[derive(Debug)]
#[cfg_attr(feature = "serde", derive(Deserialize), serde(deny_unknown_fields))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct StockCount {
    pub quantity: NonNegative<Scalar>,
    pub unit: CountUnit,
    pub note: Option<NonBlank>,
}

impl StockCount {
    fn in_unit(&self, unit: MaterialUnit) -> Result<NonNegative<Scalar>, Error> {
        match (self.unit, unit) {
            (CountUnit::Gram, MaterialUnit::Gram) | (CountUnit::Metre, MaterialUnit::Metre) => Ok(self.quantity),
            (CountUnit::Piece, MaterialUnit::Piece) if self.quantity.value().is_integer() => Ok(self.quantity),
            (CountUnit::Kilogram, MaterialUnit::Gram) => {
                let mass = Mass::from_kilograms(self.quantity.value())
                    .canonicalize()
                    .map_err(|error| Error::InvalidValue(Box::new(error)))?;

                Ok(NonNegative::new(Scalar::from_number(mass.value()))?)
            }
            _ => Err(Error::InvalidValue("the count must match the reference's unit".into())),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, sqlx::Type)]
#[sqlx(transparent)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct StockMovementId(pub i64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, sqlx::Type)]
#[sqlx(type_name = "stock_operation", rename_all = "snake_case")]
#[cfg_attr(feature = "serde", derive(Serialize), serde(rename_all = "snake_case"))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema), schema(rename_all = "snake_case"))]
pub enum StockOperation {
    Count,
}

/// The physical variation and balance in the reference's unit at the time.
#[derive(Debug)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct StockChange {
    /// Unknown before the first count.
    #[cfg_attr(feature = "utoipa", schema(required = true))]
    pub change: Option<WideScalar>,
    pub balance: NonNegative<Scalar>,
}

impl FromRow<'_, PgRow> for StockChange {
    fn from_row(row: &PgRow) -> Result<Self, sqlx::Error> {
        let previous: Option<Scalar> = row.try_get("previous")?;
        let balance: NonNegative<Scalar> = row.try_get("balance")?;
        let change = previous.map(|before| &WideScalar::from(*balance) - &WideScalar::from(before));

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
    const TABLE: &'static str = "stock_movements";
    const ORDER_BY: &'static str = "id DESC";
}

#[derive(Debug, Clone, Copy)]
#[cfg_attr(feature = "serde", derive(Deserialize), serde(rename_all = "lowercase"))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema), schema(rename_all = "lowercase"))]
pub enum MovementOrder {
    Date,
    Movement,
    Change,
    Balance,
}

/// A page of movements, most recently recorded first unless an order is specified.
#[derive(Default, Clone, Copy)]
pub struct HistoryPage {
    pub offset: usize,
    pub limit: Option<NonZeroUsize>,
    pub sort: Option<MovementOrder>,
    pub descending: bool,
}

impl HistoryPage {
    fn order(&self) -> String {
        let column = match self.sort {
            None => return StockMovement::ORDER_BY.into(),
            Some(MovementOrder::Date) => "occurred_at",
            Some(MovementOrder::Movement) => "(operation, coalesce(note, ''))",
            Some(MovementOrder::Change) => "(balance - previous)",
            Some(MovementOrder::Balance) => "balance",
        };

        let direction = if self.descending { "DESC" } else { "ASC" };

        format!("{column} {direction}, id DESC")
    }

    fn size(&self) -> usize {
        self.limit.map_or(HISTORY_LIMIT, NonZeroUsize::get).min(HISTORY_LIMIT)
    }
}

#[derive(Default)]
pub struct StockMovementFilter {
    pub environment_id: Option<EnvironmentId>,
    pub reference: Option<StockReference>,
    pub page: Option<HistoryPage>,
}

impl StockMovementFilter {
    const MATCH: &'static str = "FROM stock_movements WHERE ($1::bigint IS NULL OR environment_id = $1)
                                     AND ($2::stock_reference IS NOT DISTINCT FROM NULL OR reference = $2)";

    async fn count(&self, transaction: &mut Transaction<'_>) -> Result<usize, Error> {
        let count = sqlx::query_scalar(AssertSqlSafe(format!("SELECT count(*) {}", Self::MATCH)))
            .bind(self.environment_id)
            .bind(self.reference)
            .fetch_one(transaction.executor())
            .await?;

        usize::from_sql(count)
    }
}

impl<C: Connection> ReadOnlyRepository<StockMovement> for C {
    type Filter = StockMovementFilter;

    async fn find(&mut self, filter: StockMovementFilter) -> Result<Vec<Record<StockMovement>>, Error> {
        let page = filter.page.unwrap_or_default();

        let query = format!(
            "SELECT * {} ORDER BY {} LIMIT $3 OFFSET $4",
            StockMovementFilter::MATCH,
            page.order()
        );

        Ok(sqlx::query_as(AssertSqlSafe(query))
            .bind(filter.environment_id)
            .bind(filter.reference)
            .bind(filter.page.map(|page| page.size().to_sql()))
            .bind(page.offset.to_sql())
            .fetch_all(self.executor())
            .await?)
    }
}

/// Physical and available totals include only counted references. They are unknown when none have been counted.
#[derive(Debug, Default)]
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
    fn for_item(reference: StockReference, physical: Option<NonNegative<Scalar>>) -> Self {
        let Some(quantity) = physical else {
            return Self::default();
        };

        Self {
            physical: Some(WideScalar::from(*quantity)),
            reserved: Some(WideScalar::default()),
            available: Some(WideScalar::from(*quantity)),
            defects: (reference.kind == StockKind::ProductVariant).then_some(0),
            reorder: reference.reorder(*quantity),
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
#[derive(Debug)]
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
            figures: StockFigures::for_item(reference, row.try_get("physical")?),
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
}

impl<C: Connection> View<StockRow> for C {
    type Filter = StockFilter;

    async fn find(&mut self, filter: StockFilter) -> Result<Vec<StockRow>, Error> {
        Ok(sqlx::query_as(include_str!("../../sql/stock.sql"))
            .bind(filter.environment_id)
            .bind(filter.kind)
            .bind(filter.reference)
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

    /// The references of this kind and their grouped balances.
    pub async fn list(&self, database: &mut impl Connection, kind: StockKind) -> Result<StockList, Error> {
        let rows = database
            .view::<StockRow>()
            .find(StockFilter {
                environment_id: Some(self.0.id),
                kind: Some(kind),
                reference: None,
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

    /// Up to 20 movements and the total matching the reference, including deleted references.
    pub async fn history(
        &self,
        transaction: &mut Transaction<'_>,
        reference: Option<StockReference>,
        page: HistoryPage,
    ) -> Result<StockMovementPage, Error> {
        let filter = StockMovementFilter {
            environment_id: Some(self.0.id),
            reference,
            page: Some(page),
        };

        let total = filter.count(transaction).await?;
        let records = transaction.repository::<StockMovement>().find(filter).await?;

        Ok(Page::new(records, page.offset, total))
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
}

pub enum StockEdit {
    Count(StockCount),
    Bin(Option<NonBlank>),
}

impl StockDetail {
    /// Reads the reference, after applying any edit in the same transaction. Fails with [Error::NotFound]
    /// for an unknown reference or environment and [Error::InvalidValue] for a missing workshop choice,
    /// a fractional piece or a count in an incompatible unit.
    pub async fn apply(
        database: &mut impl Connection,
        environment_id: Option<EnvironmentId>,
        reference: StockReference,
        edit: Option<StockEdit>,
    ) -> Result<Self, Error> {
        let mut transaction = database.begin_with(IsolationLevel::RepeatableRead).await?;
        let workshop = Workshop::resolve(&mut transaction, environment_id).await?;
        let environment_id = workshop.0.id;

        if edit.is_some() && reference.kind == StockKind::Material {
            transaction
                .repository::<Material>()
                .lock(MaterialId(reference.id))
                .await?;
        }

        let rows = transaction
            .view::<StockRow>()
            .find(StockFilter {
                environment_id: Some(environment_id),
                kind: None,
                reference: Some(reference),
            })
            .await?;

        let mut item = rows.into_iter().next().ok_or(Error::NotFound)?.item;

        if let Some(edit) = edit {
            item.apply(&mut transaction, &workshop.0, edit).await?;
        }

        let history = workshop
            .history(&mut transaction, Some(reference), HistoryPage::default())
            .await?;

        transaction.commit().await?;

        Ok(Self {
            environment_id,
            item,
            history,
        })
    }
}

impl StockItem {
    async fn apply(
        &mut self,
        transaction: &mut Transaction<'_>,
        environment: &Record<Environment>,
        edit: StockEdit,
    ) -> Result<(), Error> {
        match edit {
            StockEdit::Bin(bin) => {
                sqlx::query(
                    "INSERT INTO stock_balances (environment_id, reference, unit, bin) VALUES ($1, $2, $3, $4)
                     ON CONFLICT (environment_id, reference) DO UPDATE SET bin = excluded.bin",
                )
                .bind(environment.id)
                .bind(self.reference)
                .bind(self.unit)
                .bind(&bin)
                .execute(transaction.executor())
                .await?;

                self.bin = bin;
            }
            StockEdit::Count(count) => {
                let balance = count.in_unit(self.unit)?;

                sqlx::query(
                    "WITH counted AS (
                         INSERT INTO stock_balances (environment_id, reference, unit, physical) VALUES ($1, $2, $3, $4)
                         ON CONFLICT (environment_id, reference) DO UPDATE SET physical = excluded.physical
                         RETURNING old.physical AS previous
                     )
                     INSERT INTO stock_movements
                         (environment_id, reference, unit, balance, previous, environment_name, name, sku, operation, note)
                     SELECT $1, $2, $3, $4, previous, $5, $6, $7, 'count', $8 FROM counted",
                )
                .bind(environment.id)
                .bind(self.reference)
                .bind(self.unit)
                .bind(balance)
                .bind(&environment.name)
                .bind(&self.name)
                .bind(&self.sku)
                .bind(&count.note)
                .execute(transaction.executor())
                .await?;

                self.figures = StockFigures::for_item(self.reference, Some(balance));
            }
        }

        Ok(())
    }
}
