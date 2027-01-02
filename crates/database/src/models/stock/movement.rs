//! Changes to stock that share one operation and are accepted or refused together.

use std::collections::HashSet;

use acebau_unit::{Price, Scalar, WideScalar};
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use super::{
    CountUnit, DefectSeverity, NewStockDefect, StockDefectId, StockFigures, StockItem, StockMovement, StockMovementId,
    StockOperation, StockReference, StockRow, Workshop,
};
use crate::{
    Connection, Error, Executor, Handle, IsolationLevel, Transaction,
    handle::AsRepository,
    models::{Environment, EnvironmentId, MaterialUnit},
    types::{NonBlank, NonNegative},
};

const MAX_BATCH_NOTE_BYTES: usize = 2 * 1024 * 1024;

/// A movement that cannot be made against the current balances.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum StockError {
    #[error("count the reference in the workshop first")]
    Uncounted,
    #[error("the quantity exceeds available stock")]
    Unavailable,
    #[error("the quantity exceeds the reservation")]
    NotReserved,
    #[error("the count is below the protected quantity")]
    Protected,
    #[error("the balance has changed")]
    Changed,
}

/// Operations that can apply to a batch. A defect always identifies a single affected unit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Deserialize), serde(rename_all = "snake_case"))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema), schema(rename_all = "snake_case"))]
pub enum BatchOperation {
    Count,
    Receipt,
    Withdraw,
    Reserve,
    Release,
    Transfer,
    Reset,
}

impl From<BatchOperation> for StockOperation {
    fn from(operation: BatchOperation) -> Self {
        match operation {
            BatchOperation::Count => Self::Count,
            BatchOperation::Receipt => Self::Receipt,
            BatchOperation::Withdraw => Self::Withdraw,
            BatchOperation::Reserve => Self::Reserve,
            BatchOperation::Release => Self::Release,
            BatchOperation::Transfer => Self::Transfer,
            BatchOperation::Reset => Self::Reset,
        }
    }
}

/// One movement per reference. The quantity is positive except for a count or a reset.
#[derive(Debug)]
#[cfg_attr(feature = "serde", derive(Deserialize), serde(deny_unknown_fields))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct StockLine {
    pub reference: StockReference,
    pub quantity: NonNegative<Scalar>,
    pub unit: CountUnit,
    /// The physical count in the receiving workshop's base unit, required only before its first receipt or transfer in.
    pub opening_count: Option<NonNegative<Scalar>>,
    /// The actual cost of this entire lot in euros, for a receipt only.
    pub lot_cost: Option<NonNegative<Price>>,
    /// Required only for a reset. Confirm zero against the last movement shown with the balance.
    pub expected_movement_id: Option<StockMovementId>,
}

/// One or more distinct references in the same workshop.
#[derive(Debug)]
#[cfg_attr(feature = "serde", derive(Deserialize), serde(deny_unknown_fields))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct StockBatch {
    pub operation: BatchOperation,
    /// For counts only, require every reference to be uncounted. Defaults to false.
    #[cfg_attr(feature = "serde", serde(default))]
    pub uncounted_only: bool,
    /// The receiving workshop, required only for a transfer.
    pub destination_id: Option<EnvironmentId>,
    /// For example, the supplier or their reference for a receipt. The note may occupy up to 2 MiB
    /// across all movements, including both sides of each transfer.
    pub note: Option<NonBlank>,
    pub lines: Vec<StockLine>,
}

/// Both sides of a transfer, otherwise only the chosen workshop. All quantities use the reference's base unit.
#[derive(Debug)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct StockEffect {
    pub before: StockFigures,
    pub after: StockFigures,
    #[cfg_attr(feature = "utoipa", schema(required = true))]
    pub destination_before: Option<StockFigures>,
    #[cfg_attr(feature = "utoipa", schema(required = true))]
    pub destination_after: Option<StockFigures>,
}

/// The effect of every line in request order.
#[derive(Debug)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct StockPreview {
    pub lines: Vec<StockEffect>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum MovementMode {
    Preview,
    Record,
}

impl StockBatch {
    fn validate(&self) -> Result<(), Error> {
        if self.lines.is_empty() || (self.operation == BatchOperation::Transfer) != self.destination_id.is_some() {
            return Err(Error::InvalidValue(
                "a movement needs lines and only a transfer needs a destination".into(),
            ));
        }

        if self.uncounted_only && self.operation != BatchOperation::Count {
            return Err(Error::InvalidValue(
                "only counts can require uncounted references".into(),
            ));
        }

        let sides = if self.operation == BatchOperation::Transfer {
            2
        } else {
            1
        };

        if let Some(note) = &self.note
            && note.as_str().len() > MAX_BATCH_NOTE_BYTES / self.lines.len() / sides
        {
            return Err(Error::InvalidValue(
                "the combined notes of this batch exceed 2 MiB".into(),
            ));
        }

        Ok(())
    }
}

impl<C: Connection> Handle<'_, C, StockMovement, AsRepository> {
    /// Previews or records all lines together, including any opening counts.
    /// Fails with [Error::NotFound] for unknown references or workshops, [Error::InvalidValue] for an
    /// invalid combination, quantity, unit or duplicate, and [Error::Stock] for a balance that disallows the change.
    /// Requires at least repeatable read inside a transaction.
    pub async fn apply_batch(
        mut self,
        environment_id: Option<EnvironmentId>,
        batch: &StockBatch,
        mode: MovementMode,
    ) -> Result<StockPreview, Error> {
        batch.validate()?;

        let mut transaction = self.begin_with(IsolationLevel::RepeatableRead).await?;
        let source = transaction.repository::<Environment>().workshop(environment_id).await?;

        let destination = match batch.destination_id {
            Some(id) if id == source.id => return Err(Error::InvalidValue("choose a different destination".into())),
            Some(id) => Some(transaction.repository::<Environment>().fetch_by_id(id).await?),
            None => None,
        };

        let mut references = HashSet::new();
        let mut lines = Vec::with_capacity(batch.lines.len());

        for line in &batch.lines {
            if !references.insert(line.reference) {
                return Err(Error::InvalidValue("a reference may appear only once".into()));
            }

            if mode == MovementMode::Record {
                transaction.repository::<StockItem>().lock_unit(line.reference).await?;
            }

            let mut item = transaction.view::<StockRow>().item(source.id, line.reference).await?;

            if batch.uncounted_only && item.figures.physical.is_some() {
                return Err(StockError::Changed.into());
            }

            let before = item.figures.clone();
            let quantity = line.unit.convert(line.quantity, item.unit)?;

            line.validate(batch.operation, &item)?;

            if batch.operation == BatchOperation::Receipt {
                transaction
                    .repository::<StockMovement>()
                    .open(&mut item, mode, &source, line.opening_count)
                    .await?;
            }

            let movement = Movement {
                workshop: &source,
                operation: batch.operation.into(),
                defect_id: None,
                severity: None,
                quantity,
                note: batch.note.as_ref(),
                lot_cost: line.lot_cost,
                other: destination.as_ref().map(Transfer::To),
            };

            transaction
                .repository::<StockMovement>()
                .move_stock(&mut item, mode, movement)
                .await?;

            let mut effect = StockEffect {
                before,
                after: item.figures,
                destination_before: None,
                destination_after: None,
            };

            if let Some(destination) = &destination {
                let mut receiving = transaction
                    .view::<StockRow>()
                    .item(destination.id, line.reference)
                    .await?;

                effect.destination_before = Some(receiving.figures.clone());
                transaction
                    .repository::<StockMovement>()
                    .open(&mut receiving, mode, destination, line.opening_count)
                    .await?;

                let arrival = Movement {
                    workshop: destination,
                    other: Some(Transfer::From(&source)),
                    ..movement
                };

                transaction
                    .repository::<StockMovement>()
                    .move_stock(&mut receiving, mode, arrival)
                    .await?;
                effect.destination_after = Some(receiving.figures);
            }

            lines.push(effect);
        }

        transaction.commit().await?;

        Ok(StockPreview { lines })
    }
}

impl StockLine {
    fn validate(&self, operation: BatchOperation, item: &StockItem) -> Result<(), Error> {
        if self.lot_cost.is_some() && operation != BatchOperation::Receipt
            || self.opening_count.is_some() && !matches!(operation, BatchOperation::Receipt | BatchOperation::Transfer)
            || self.expected_movement_id.is_some() != (operation == BatchOperation::Reset)
        {
            return Err(Error::InvalidValue("the line does not match the operation".into()));
        }

        if operation == BatchOperation::Reset {
            if self.quantity != NonNegative::default() {
                return Err(Error::InvalidValue("a reset sets the balance to zero".into()));
            }

            if self.expected_movement_id != item.last_movement_id
                || item.figures.physical == Some(WideScalar::default())
            {
                return Err(StockError::Changed.into());
            }
        } else if operation != BatchOperation::Count && self.quantity == NonNegative::default() {
            return Err(Error::InvalidValue("the quantity must be positive".into()));
        }

        Ok(())
    }
}

#[derive(Clone, Copy)]
enum Transfer<'a> {
    To(&'a Workshop),
    From(&'a Workshop),
}

#[derive(Clone, Copy)]
pub(super) struct Movement<'a> {
    workshop: &'a Workshop,
    operation: StockOperation,
    quantity: NonNegative<Scalar>,
    note: Option<&'a NonBlank>,
    lot_cost: Option<NonNegative<Price>>,
    other: Option<Transfer<'a>>,
    defect_id: Option<StockDefectId>,
    severity: Option<DefectSeverity>,
}

impl<'a> Movement<'a> {
    pub(super) fn count(workshop: &'a Workshop, quantity: NonNegative<Scalar>, note: Option<&'a NonBlank>) -> Self {
        Self {
            workshop,
            operation: StockOperation::Count,
            quantity,
            note,
            lot_cost: None,
            other: None,
            defect_id: None,
            severity: None,
        }
    }

    pub(super) fn defect(
        workshop: &'a Workshop,
        operation: StockOperation,
        defect_id: Option<StockDefectId>,
        defect: &'a NewStockDefect,
    ) -> Result<Self, Error> {
        Ok(Self {
            workshop,
            operation,
            quantity: NonNegative::new(Scalar::from_number(1))?,
            note: Some(&defect.description),
            lot_cost: None,
            other: None,
            defect_id,
            severity: Some(defect.severity),
        })
    }

    fn after(&self, item: &StockItem) -> Result<StockFigures, Error> {
        if item.unit == MaterialUnit::Piece && !self.quantity.value().is_integer() {
            return Err(Error::InvalidValue("only whole pieces can be moved".into()));
        }

        let amount = WideScalar::from(*self.quantity);
        let mut reserved = item.figures.reserved.clone().unwrap_or_default();
        let mut defects = item.figures.defects.unwrap_or_default();
        let current = item.figures.physical.as_ref().ok_or(StockError::Uncounted);

        let physical = match self.operation {
            StockOperation::Count | StockOperation::Reset => amount,
            StockOperation::Receipt => current? + &amount,
            StockOperation::Transfer if matches!(self.other, Some(Transfer::From(_))) => current? + &amount,
            StockOperation::Withdraw | StockOperation::Transfer => current? - &amount,
            StockOperation::DefectReported => {
                defects += 1;

                current?.clone()
            }
            StockOperation::DefectUpdated => current?.clone(),
            StockOperation::DefectRemoved | StockOperation::Sale => {
                defects = defects.checked_sub(1).ok_or(StockError::Changed)?;

                if self.operation == StockOperation::Sale {
                    current? - &amount
                } else {
                    current?.clone()
                }
            }
            StockOperation::Reserve => {
                reserved = &reserved + &amount;

                current?.clone()
            }
            StockOperation::Release => {
                let physical = current?;

                if reserved < amount {
                    return Err(StockError::NotReserved.into());
                }

                reserved = &reserved - &amount;

                physical.clone()
            }
        };

        let figures = StockFigures::for_item(item.reference, physical, reserved, defects);

        if figures
            .available
            .as_ref()
            .is_some_and(|available| available < &WideScalar::default())
        {
            let error = match self.operation {
                StockOperation::Count | StockOperation::Reset => StockError::Protected,
                _ => StockError::Unavailable,
            };

            return Err(error.into());
        }

        Ok(figures)
    }
}

impl Handle<'_, Transaction<'_>, StockMovement, AsRepository> {
    async fn open(
        self,
        item: &mut StockItem,
        mode: MovementMode,
        workshop: &Workshop,
        count: Option<NonNegative<Scalar>>,
    ) -> Result<(), Error> {
        if let Some(count) = count {
            if item.figures.physical.is_some() {
                return Err(StockError::Changed.into());
            }

            self.move_stock(item, mode, Movement::count(workshop, count, None))
                .await?;
        }

        Ok(())
    }

    pub(super) async fn move_stock(
        mut self,
        item: &mut StockItem,
        mode: MovementMode,
        movement: Movement<'_>,
    ) -> Result<(), Error> {
        item.figures = movement.after(item)?;

        if mode == MovementMode::Record {
            let other = movement.other.map(|transfer| match transfer {
                Transfer::To(other) | Transfer::From(other) => &other.name,
            });

            let id = sqlx::query_scalar(
                "WITH changed AS (
                     INSERT INTO stock_balances (environment_id, reference, unit, physical, reserved)
                     VALUES ($1, $2, $3, $4::text::numeric, $5::text::numeric)
                     ON CONFLICT (environment_id, reference) DO UPDATE
                         SET physical = excluded.physical, reserved = excluded.reserved
                     RETURNING old.physical AS previous, physical
                 )
                 INSERT INTO stock_movements (environment_id, reference, unit, balance, previous,
                     environment_name, name, sku, operation, note, quantity, lot_cost, other_environment_name, defect_id, severity)
                 SELECT $1, $2, $3, physical, previous, $6, $7, $8, $9, $10, $11, $12, $13,
                     CASE WHEN $9 = 'defect_reported' THEN nextval('stock_defect_ids') ELSE $14 END, $15
                 FROM changed
                 RETURNING id",
            )
            .bind(movement.workshop.id)
            .bind(item.reference)
            .bind(item.unit)
            .bind(&item.figures.physical)
            .bind(&item.figures.reserved)
            .bind(&movement.workshop.name)
            .bind(&item.name)
            .bind(&item.sku)
            .bind(movement.operation)
            .bind(movement.note)
            .bind(movement.quantity)
            .bind(movement.lot_cost)
            .bind(other)
            .bind(movement.defect_id)
            .bind(movement.severity)
            .fetch_one(self.executor())
            .await?;

            item.last_movement_id = Some(id);
        }

        Ok(())
    }
}
