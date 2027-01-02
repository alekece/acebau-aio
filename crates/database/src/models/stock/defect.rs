//! Defective finished units protected from ordinary withdrawals and reservations.

use acebau_unit::WidePrice;
use derive_more::{Deref, Display};
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use sqlx::{AssertSqlSafe, FromRow};

use super::{Movement, MovementMode, StockDetail, StockKind, StockOperation, StockPage, StockReference, Workshop};
use crate::{
    Connection, Error, Executor, Identity, IsolationLevel, Page, ReadOnlyRepository, Record, SqlCompat, Transaction,
    models::{EnvironmentId, ProductId, ProductVariantId},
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

impl DefectPage {
    fn order(&self) -> String {
        let column = match self.sort {
            None => return StockDefect::ORDER_BY.into(),
            Some(DefectOrder::Name) => "name",
            Some(DefectOrder::Description) => "description",
            Some(DefectOrder::Severity) => "severity",
            Some(DefectOrder::Discount) => "discount",
        };

        let direction = if self.descending { "DESC" } else { "ASC" };

        format!("{column} {direction}, id")
    }
}

#[derive(Default)]
pub struct StockDefectFilter {
    pub environment_id: Option<EnvironmentId>,
    pub product_id: Option<ProductId>,
    pub variant_id: Option<ProductVariantId>,
    pub page: Option<DefectPage>,
}

impl StockDefectFilter {
    const MATCH: &'static str = "WHERE ($1::bigint IS NULL OR environment_id = $1)
                                   AND ($2::bigint IS NULL OR product_id = $2)
                                   AND ($3::bigint IS NULL OR variant_id = $3)";

    async fn count(&self, transaction: &mut Transaction<'_>) -> Result<usize, Error> {
        let count = sqlx::query_scalar(AssertSqlSafe(format!(
            "SELECT count(*) FROM {} {}",
            StockDefect::TABLE,
            Self::MATCH
        )))
        .bind(self.environment_id)
        .bind(self.product_id)
        .bind(self.variant_id)
        .fetch_one(transaction.executor())
        .await?;

        usize::from_sql(count)
    }
}

impl<C: Connection> ReadOnlyRepository<StockDefect> for C {
    type Filter = StockDefectFilter;

    async fn find(&mut self, filter: StockDefectFilter) -> Result<Vec<StockDefectRecord>, Error> {
        let page = filter.page.unwrap_or_default();

        let query = format!(
            "SELECT * FROM {} {} ORDER BY {} LIMIT $4 OFFSET $5",
            StockDefect::TABLE,
            StockDefectFilter::MATCH,
            page.order()
        );

        Ok(sqlx::query_as(AssertSqlSafe(query))
            .bind(filter.environment_id)
            .bind(filter.product_id)
            .bind(filter.variant_id)
            .bind(filter.page.map(|page| page.size().to_sql()))
            .bind(page.offset.to_sql())
            .fetch_all(self.executor())
            .await?)
    }
}

impl Workshop {
    /// Up to 20 affected units still present and the total matching both optional catalogue filters.
    pub async fn defects(
        &self,
        transaction: &mut Transaction<'_>,
        product_id: Option<ProductId>,
        variant_id: Option<ProductVariantId>,
        page: DefectPage,
    ) -> Result<StockDefectPage, Error> {
        let filter = StockDefectFilter {
            environment_id: Some(self.0.id),
            product_id,
            variant_id,
            page: Some(page),
        };

        let total = filter.count(transaction).await?;
        let records = transaction.repository::<StockDefect>().find(filter).await?;

        Ok(Page::new(records, page.offset, total))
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

impl DefectAction {
    /// Records a change to one unit and returns the resulting balance and history. Fails with
    /// [Error::NotFound] for an unknown workshop, variant or active defect in that workshop,
    /// [Error::InvalidValue] when a workshop choice is required, or [Error::Stock] when no unit is available.
    pub async fn apply(
        self,
        database: &mut impl Connection,
        environment_id: Option<EnvironmentId>,
    ) -> Result<StockDetail, Error> {
        let mut transaction = database.begin_with(IsolationLevel::RepeatableRead).await?;
        let workshop = Workshop::resolve(&mut transaction, environment_id).await?;

        let (operation, id, defect) = match self {
            Self::Report(new) => (Some(StockOperation::DefectReported), None, new),
            Self::Change(id, edit) => {
                let current = transaction.repository::<StockDefect>().fetch_by_id(id).await?.data;

                if current.environment_id != workshop.0.id {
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
        let mut item = workshop.item(&mut transaction, reference).await?;

        if let Some(operation) = operation {
            let movement = Movement::defect(&workshop, operation, id, &defect)?;

            item.move_stock(&mut transaction, MovementMode::Record, movement)
                .await?;
        }

        StockDetail::finish(transaction, &workshop, item).await
    }
}
