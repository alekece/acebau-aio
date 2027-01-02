//! Defective finished units protected from ordinary withdrawals and reservations.

use acebau_unit::WidePrice;
use derive_more::{Deref, Display};
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, Postgres, QueryBuilder};

use super::{
    Movement, MovementMode, StockDetail, StockKind, StockMovement, StockOperation, StockPage, StockReference, StockRow,
    StockSelection,
};
use crate::{
    Connection, Error, Handle, Identity, IsolationLevel, Page, ReadOnlyRepository, Record,
    handle::AsRepository,
    models::{Environment, EnvironmentId, ProductId, ProductVariantId},
    types::{NonBlank, WholePercentage},
};

pub type StockDefectRecord = Record<StockDefect>;
pub type StockDefectPage = Page<StockDefectRecord>;
pub type DefectPage = StockPage<DefectOrder>;

/// A nonblank defect description of at most 1,024 characters, excluding surrounding whitespace.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Display, Deref, sqlx::Type)]
#[sqlx(transparent, no_pg_array)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(try_from = "NonBlank"))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema), schema(value_type = String, max_length = 1024))]
pub struct DefectDescription(NonBlank);

impl TryFrom<NonBlank> for DefectDescription {
    type Error = &'static str;

    fn try_from(value: NonBlank) -> Result<Self, Self::Error> {
        if value.as_str().chars().count() > 1024 {
            return Err("a defect description can hold at most 1,024 characters");
        }

        Ok(Self(value))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, sqlx::Type)]
#[sqlx(transparent)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct StockDefectId(pub i64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, sqlx::Type)]
#[sqlx(type_name = "defect_severity", rename_all = "snake_case")]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "snake_case"))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema), schema(rename_all = "snake_case"))]
pub enum DefectSeverity {
    Minor,
    Moderate,
    Major,
}

/// One affected unit still in stock, with the current discount for its severity.
#[derive(Debug, FromRow)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct StockDefect {
    pub environment_id: EnvironmentId,
    pub variant_id: ProductVariantId,
    pub product_id: ProductId,
    pub name: NonBlank,
    pub description: DefectDescription,
    pub severity: DefectSeverity,
    pub discount: WholePercentage,
    /// The discounted public price excluding VAT, absent only on an unpriced variant.
    #[cfg_attr(feature = "utoipa", schema(required = true))]
    pub discounted_price: Option<WidePrice>,
}

impl Identity for StockDefect {
    type Id = StockDefectId;
    const TABLE: &'static str = "stock_defects";
}

#[derive(Debug, Clone, Copy)]
#[cfg_attr(feature = "serde", derive(Deserialize), serde(rename_all = "lowercase"))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema), schema(rename_all = "lowercase"))]
pub enum DefectOrder {
    Name,
    Description,
    Severity,
    Discount,
}

#[derive(Default)]
pub struct StockDefectFilter {
    pub environment_id: Option<EnvironmentId>,
    pub product_id: Option<ProductId>,
    pub variant_id: Option<ProductVariantId>,
    pub page: Option<DefectPage>,
}

impl StockSelection for StockDefectFilter {
    type Order = DefectOrder;

    fn workshop(&mut self) -> &mut Option<EnvironmentId> {
        &mut self.environment_id
    }

    fn page(&mut self) -> &mut Option<DefectPage> {
        &mut self.page
    }

    fn column(order: &Self::Order) -> &'static str {
        match order {
            DefectOrder::Name => "name",
            DefectOrder::Description => "description",
            DefectOrder::Severity => "severity",
            DefectOrder::Discount => "discount",
        }
    }

    fn restrict(&self, query: &mut QueryBuilder<Postgres>) {
        if let Some(product_id) = self.product_id {
            query.push(" AND product_id = ").push_bind(product_id);
        }

        if let Some(variant_id) = self.variant_id {
            query.push(" AND variant_id = ").push_bind(variant_id);
        }
    }
}

impl<C: Connection> ReadOnlyRepository<StockDefect> for C {
    type Filter = StockDefectFilter;

    async fn find(&mut self, filter: StockDefectFilter) -> Result<Vec<StockDefectRecord>, Error> {
        self.repository::<StockDefect>().stock_records(filter).await
    }
}

/// A defect on one unit otherwise available at full price.
#[derive(Debug)]
#[cfg_attr(feature = "serde", derive(Deserialize), serde(deny_unknown_fields))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct NewStockDefect {
    pub variant_id: ProductVariantId,
    pub description: DefectDescription,
    pub severity: DefectSeverity,
}

/// Changes to an existing defect. Omitted fields keep their values.
#[derive(Debug)]
#[cfg_attr(feature = "serde", derive(Deserialize), serde(deny_unknown_fields))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct StockDefectPatch {
    #[cfg_attr(
        feature = "serde",
        serde(default, deserialize_with = "serde_with::rust::unwrap_or_skip::deserialize")
    )]
    #[cfg_attr(feature = "utoipa", schema(nullable = false))]
    pub description: Option<DefectDescription>,
    #[cfg_attr(
        feature = "serde",
        serde(default, deserialize_with = "serde_with::rust::unwrap_or_skip::deserialize")
    )]
    #[cfg_attr(feature = "utoipa", schema(nullable = false))]
    pub severity: Option<DefectSeverity>,
}

pub enum DefectAction {
    Report(NewStockDefect),
    Change(StockDefectId, DefectEdit),
}

pub enum DefectEdit {
    Update(StockDefectPatch),
    Remove,
    Sell,
}

impl DefectEdit {
    fn apply(self, defect: &mut NewStockDefect) -> Option<StockOperation> {
        match self {
            Self::Update(patch) => {
                let description = patch.description.filter(|value| *value != defect.description);
                let severity = patch.severity.filter(|value| *value != defect.severity);

                if description.is_none() && severity.is_none() {
                    return None;
                }

                if let Some(description) = description {
                    defect.description = description;
                }

                if let Some(severity) = severity {
                    defect.severity = severity;
                }

                Some(StockOperation::DefectUpdated)
            }
            Self::Remove => Some(StockOperation::DefectRemoved),
            Self::Sell => Some(StockOperation::Sale),
        }
    }
}

impl<C: Connection> Handle<'_, C, StockDefect, AsRepository> {
    /// Up to 20 affected units still present and the total matching both optional catalogue filters.
    /// Fails with [Error::NotFound] for an unknown workshop, [Error::InvalidValue] when a choice is required
    /// or [Error::IsolationLevel] inside a transaction weaker than repeatable read.
    pub async fn defects(self, filter: StockDefectFilter) -> Result<StockDefectPage, Error> {
        self.workshop_page(filter).await
    }

    /// Records a change to one unit and returns the resulting balance and history. Fails with
    /// [Error::NotFound] for an unknown workshop, variant or active defect in that workshop,
    /// [Error::InvalidValue] when a workshop choice is required, or [Error::Stock] when no unit is available.
    /// Requires at least repeatable read inside a transaction.
    pub async fn apply(
        mut self,
        environment_id: Option<EnvironmentId>,
        action: DefectAction,
    ) -> Result<StockDetail, Error> {
        let mut transaction = self.begin_with(IsolationLevel::RepeatableRead).await?;
        let workshop = transaction.repository::<Environment>().workshop(environment_id).await?;

        let (operation, id, defect) = match action {
            DefectAction::Report(new) => (Some(StockOperation::DefectReported), None, new),
            DefectAction::Change(id, edit) => {
                let current = transaction.repository::<StockDefect>().fetch_by_id(id).await?.data;

                if current.environment_id != workshop.id {
                    return Err(Error::NotFound);
                }

                let mut defect = NewStockDefect {
                    variant_id: current.variant_id,
                    description: current.description,
                    severity: current.severity,
                };

                (edit.apply(&mut defect), Some(id), defect)
            }
        };

        let reference = StockReference::new(StockKind::ProductVariant, defect.variant_id.0, None)?;
        let mut item = transaction.view::<StockRow>().item(workshop.id, reference).await?;

        if let Some(operation) = operation {
            let movement = Movement::defect(&workshop, operation, id, &defect)?;

            transaction
                .repository::<StockMovement>()
                .move_stock(&mut item, MovementMode::Record, movement)
                .await?;
        }

        let detail = transaction.view::<StockDetail>().for_item(workshop.id, item).await?;

        transaction.commit().await?;

        Ok(detail)
    }
}
