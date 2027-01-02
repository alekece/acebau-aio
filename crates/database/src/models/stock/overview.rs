//! Stock requiring attention in a single workshop.

use std::collections::HashMap;

use acebau_unit::{Scalar, WideScalar};
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use super::{StockFilter, StockItem, StockKind, StockPage, StockPeriod, StockReference, StockRow};
use crate::{
    Connection, Error, Executor, Handle, IsolationLevel, Page,
    handle::AsView,
    models::{Environment, EnvironmentId, FilamentId, MaterialId, MaterialUnit, Offer, OfferItem},
    types::{NonBlank, Positive},
};

type StockPurchasePage = Page<StockPurchase>;
type IdleFilamentPage = Page<IdleFilament>;

#[derive(Debug, Clone, Copy, Default)]
#[cfg_attr(feature = "serde", derive(Deserialize), serde(rename_all = "lowercase"))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema), schema(rename_all = "lowercase"))]
pub enum PurchaseOrder {
    Name,
    #[default]
    Available,
}

/// Independent pages of equal size. The period applies only to idle filaments.
#[derive(Default)]
pub struct OverviewFilter {
    pub environment_id: Option<EnvironmentId>,
    pub period: StockPeriod,
    pub idle_offset: usize,
    pub purchases: StockPage<PurchaseOrder>,
}

impl OverviewFilter {
    fn page<T>(&self, rows: Vec<T>, offset: usize) -> Page<T> {
        let total = rows.len();
        let records = rows.into_iter().skip(offset).take(self.purchases.size()).collect();

        Page::new(records, offset, total)
    }
}

/// A colour physically present with no withdrawals in the selected period.
#[derive(Debug)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct IdleFilament {
    pub item: StockItem,
    pub range: NonBlank,
}

/// A supply at its purchase threshold. Quantities use the item's unit.
#[derive(Debug)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct StockPurchase {
    pub item: StockItem,
    /// Consumption in the last 30 days.
    pub withdrawals: WideScalar,
    /// Consumption less availability, zero if covered and unknown without consumption.
    #[cfg_attr(feature = "utoipa", schema(required = true))]
    pub shortfall: Option<WideScalar>,
    /// Quantity ordered together from the best offer, unknown without an offer.
    #[cfg_attr(feature = "utoipa", schema(required = true))]
    pub lot_size: Option<WideScalar>,
    #[cfg_attr(feature = "utoipa", schema(value_type = Option<Positive<i32>>, required = true))]
    pub spools_per_pack: Option<Positive<i32>>,
    /// Number of whole lots to order.
    #[cfg_attr(feature = "utoipa", schema(required = true))]
    pub lots: Option<WideScalar>,
    /// Total number of 1 kg spools for a filament order.
    #[cfg_attr(feature = "utoipa", schema(required = true))]
    pub spools: Option<WideScalar>,
    /// Quantity to receive, zero for a covered need and unknown without consumption or an offer for a shortfall.
    #[cfg_attr(feature = "utoipa", schema(required = true))]
    pub purchase: Option<WideScalar>,
    #[cfg_attr(feature = "utoipa", schema(required = true))]
    pub after_receipt: Option<WideScalar>,
}

impl StockPurchase {
    fn suggest(item: StockItem, withdrawals: WideScalar, offer: Option<&Offer>) -> Self {
        let available = item.figures.available.as_ref();
        let shortfall = available
            .filter(|_| withdrawals > WideScalar::default())
            .map(|amount| (&withdrawals - amount).max(WideScalar::default()));

        let spools_per_pack = offer.and_then(|offer| offer.spools_per_pack);
        let lot_size = offer.map(Offer::order_size);

        let lots = match (&shortfall, &lot_size) {
            (Some(need), _) if *need == WideScalar::default() => Some(WideScalar::default()),
            (Some(need), Some(size)) if item.unit == MaterialUnit::Piece => {
                let lots_per_group = size.integer_multiplier();

                need.checked_div_ceil(&(size * &lots_per_group))
                    .map(|groups| &groups * &lots_per_group)
            }
            (Some(need), Some(size)) => need.checked_div_ceil(size),
            _ => None,
        };

        let spools = lots
            .as_ref()
            .zip(spools_per_pack)
            .map(|(lots, size)| lots * &WideScalar::from(Scalar::from_number(*size)));

        let purchase = lots.as_ref().map(|lots| match &lot_size {
            Some(size) => lots * size,
            None => WideScalar::default(),
        });

        let after_receipt = available.zip(purchase.as_ref()).map(|(amount, order)| amount + order);

        Self {
            item,
            withdrawals,
            shortfall,
            lot_size,
            spools_per_pack,
            lots,
            spools,
            purchase,
            after_receipt,
        }
    }
}

struct Consumption {
    active: bool,
    withdrawals: WideScalar,
}

/// Workshop counters across all references, and a page from each list.
#[derive(Debug)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct StockOverview {
    pub environment_id: EnvironmentId,
    /// Colours and materials at their respective purchase thresholds.
    pub filaments: usize,
    pub materials: usize,
    pub uncounted: usize,
    /// Finished units set aside for a defect.
    pub defects: usize,
    pub purchases: StockPurchasePage,
    pub idle: IdleFilamentPage,
    /// Physical mass of the heaviest idle colour across all pages.
    #[cfg_attr(feature = "utoipa", schema(required = true))]
    pub heaviest: Option<WideScalar>,
}

impl<C: Connection> Handle<'_, C, StockOverview, AsView> {
    /// Returns one workshop snapshot. Fails with [Error::NotFound] for an unknown workshop or
    /// [Error::InvalidValue] when a workshop choice is required. Requires at least repeatable read inside a transaction.
    pub async fn overview(mut self, filter: OverviewFilter) -> Result<StockOverview, Error> {
        let mut transaction = self.begin_with(IsolationLevel::RepeatableRead).await?;

        let environment_id = transaction
            .repository::<Environment>()
            .workshop(filter.environment_id)
            .await?
            .id;

        let rows = transaction
            .view::<StockRow>()
            .find(StockFilter {
                environment_id: Some(environment_id),
                ..StockFilter::default()
            })
            .await?;

        let activity = sqlx::query_as::<_, (StockReference, MaterialUnit, bool, WideScalar)>(
            "SELECT reference, unit, bool_or(day > today - $2::integer),
                    coalesce(sum(quantity) FILTER (WHERE day > today - $3::integer), 0)::text
             FROM stock_activity
             WHERE environment_id = $1 AND withdrawal AND day <= today
               AND day > today - greatest($2, $3)
             GROUP BY reference, unit",
        )
        .bind(environment_id)
        .bind(filter.period as i32)
        .bind(StockPeriod::Month as i32)
        .fetch_all(transaction.executor())
        .await?
        .into_iter()
        .map(|(reference, unit, active, withdrawals)| ((reference, unit), Consumption { active, withdrawals }))
        .collect::<HashMap<_, _>>();

        let offers = transaction.repository::<Offer>().fetch_all().await?;

        transaction.commit().await?;

        let mut filaments = 0;
        let mut materials = 0;
        let mut uncounted = 0;
        let mut defects = 0;
        let mut idle = Vec::new();
        let mut purchases = Vec::new();

        for StockRow { item, group_name, .. } in rows {
            let Some(physical) = &item.figures.physical else {
                uncounted += 1;
                continue;
            };

            defects += item.figures.defects.unwrap_or_default();

            let consumption = activity.get(&(item.reference, item.unit));

            if item.reference.kind == StockKind::Filament
                && physical > &WideScalar::default()
                && !consumption.is_some_and(|c| c.active)
            {
                idle.push(IdleFilament {
                    item: item.clone(),
                    range: group_name,
                });
            }

            if item.figures.reorder {
                let key = match item.reference.kind {
                    StockKind::Filament => {
                        filaments += 1;
                        OfferItem::Filament(FilamentId(item.reference.id))
                    }
                    StockKind::Material => {
                        materials += 1;
                        OfferItem::Material(MaterialId(item.reference.id))
                    }
                    _ => continue,
                };

                purchases.push((item, key));
            }
        }

        idle.sort_by(|a, b| b.item.figures.physical.cmp(&a.item.figures.physical));
        let heaviest = idle.first().and_then(|row| row.item.figures.physical.clone());
        let idle = filter.page(idle, filter.idle_offset);

        purchases.sort_by(|(a, _), (b, _)| {
            let order = match filter.purchases.sort.unwrap_or_default() {
                PurchaseOrder::Available => a.figures.available.cmp(&b.figures.available),
                PurchaseOrder::Name => a.name.cmp(&b.name),
            };
            let order = if filter.purchases.descending {
                order.reverse()
            } else {
                order
            };

            order.then_with(|| a.name.cmp(&b.name))
        });

        let purchases = filter.page(purchases, filter.purchases.offset).map(|(item, key)| {
            let offer = Offer::best(offers.iter().filter(|offer| offer.item == key));
            let withdrawals = activity
                .get(&(item.reference, item.unit))
                .map(|c| c.withdrawals.clone())
                .unwrap_or_default();

            StockPurchase::suggest(item, withdrawals, offer.map(|offer| &offer.data))
        });

        Ok(StockOverview {
            environment_id,
            filaments,
            materials,
            uncounted,
            defects,
            purchases,
            idle,
            heaviest,
        })
    }
}
