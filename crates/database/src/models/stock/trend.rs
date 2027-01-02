//! Closing stock and consumption for a single workshop reference.

use acebau_unit::WideScalar;
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use time::Date;

use super::{StockKind, StockReference, Workshop};
use crate::{Error, Executor, Transaction, models::MaterialUnit};

/// Calendar days through today in Europe/Paris.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub enum StockPeriod {
    #[cfg_attr(feature = "serde", serde(rename = "7"))]
    Week = 7,
    #[default]
    #[cfg_attr(feature = "serde", serde(rename = "30"))]
    Month = 30,
    #[cfg_attr(feature = "serde", serde(rename = "90"))]
    Quarter = 90,
    #[cfg_attr(feature = "serde", serde(rename = "365"))]
    Year = 365,
}

/// Physical stock at the end of one day, unknown before the first count or in a different unit.
#[derive(Debug, sqlx::Type)]
#[sqlx(type_name = "record")]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct StockDay {
    pub date: Date,
    #[cfg_attr(feature = "utoipa", schema(required = true))]
    pub physical: Option<WideScalar>,
}

/// Daily balances in chronological order and totals in the current unit over the selected period.
#[derive(Debug, FromRow)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct StockTrend {
    pub days: Vec<StockDay>,
    pub unit: MaterialUnit,
    pub receipts: WideScalar,
    /// Withdrawals including sales, excluding transfers, counts and reservations.
    pub withdrawals: WideScalar,
    /// Availability divided by daily withdrawals for filaments and materials with consumption.
    #[cfg_attr(feature = "utoipa", schema(required = true))]
    pub cover_days: Option<WideScalar>,
    /// Most recent withdrawal of this reference, even before a unit change or the selected period.
    #[cfg_attr(feature = "utoipa", schema(required = true))]
    pub last_withdrawal: Option<Date>,
    /// Most recent sale, even before the selected period.
    #[cfg_attr(feature = "utoipa", schema(required = true))]
    pub last_sale: Option<Date>,
}

impl Workshop {
    /// Returns the reference's daily stock and activity, or [Error::NotFound] for an unknown reference.
    pub async fn trend(
        &self,
        transaction: &mut Transaction<'_>,
        reference: StockReference,
        period: StockPeriod,
    ) -> Result<StockTrend, Error> {
        let item = self.item(transaction, reference).await?;
        let available = match reference.kind {
            StockKind::Filament | StockKind::Material => item.figures.available,
            StockKind::PrintedPiece | StockKind::ProductVariant => None,
        };

        Ok(sqlx::query_as(include_str!("../../../sql/stock_trend.sql"))
            .bind(self.0.id)
            .bind(reference)
            .bind(period as i32)
            .bind(available)
            .bind(item.unit)
            .bind(item.figures.physical)
            .fetch_one(transaction.executor())
            .await?)
    }
}
