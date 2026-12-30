//! Income by collection month, filing charges and payments.

use std::collections::BTreeMap;

use acebau_unit::{WidePrice, WideScalar};
use sqlx::FromRow;
use time::{Date, Month};

use crate::{
    Connection, Error, Executor, Handle, IsolationLevel, Record,
    handle::AsView,
    models::{
        Authority, BankMovement, BankMovementFilter, BusinessSettings, Ca3Filing, Declaration, DeclarationId,
        DeclarationMonth, DeclarationStatus, Invoice, InvoiceId, MissingSetting, Purchase, PurchaseFilter, PurchaseId,
        Receipt, ReceiptFilter,
    },
    types::{NonBlank, NonNegative},
    views::BankMatches,
};

type ReceiptRecord = Record<Receipt>;

/// A collection from the selected period, linked to its invoice when one exists.
#[derive(FromRow)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct RecentReceipt {
    #[sqlx(flatten)]
    #[cfg_attr(feature = "serde", serde(flatten))]
    pub receipt: ReceiptRecord,
    pub invoice_id: Option<InvoiceId>,
}

/// All available months and all activities by default.
#[derive(Default)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::IntoParams), into_params(parameter_in = Query))]
pub struct AccountingFilter {
    pub year: Option<i32>,
    /// Calendar month, from 1 to 12. Requires a year.
    pub month: Option<u8>,
    pub activity: Option<NonBlank>,
}

#[derive(FromRow)]
struct History {
    first_month: Date,
    last_month: Date,
    last_closed_month: Date,
}

impl History {
    fn selection(&self, filter: &AccountingFilter) -> Result<(Date, Date), Error> {
        let invalid = || Error::InvalidValue("expected a year from 1 to 9999 and an optional calendar month".into());

        let Some(year) = filter.year else {
            return if filter.month.is_some() {
                Err(invalid())
            } else {
                Ok((self.first_month, self.last_month))
            };
        };

        if !(1..=9999).contains(&year) {
            return Err(invalid());
        }

        let start = |month| Date::from_calendar_date(year, month, 1).map_err(|_| invalid());

        if let Some(number) = filter.month {
            let period = start(Month::try_from(number).map_err(|_| invalid())?)?;

            return Ok((period, period));
        }

        let first = start(Month::January)?;
        let last = start(Month::December)?;

        if last < self.first_month || first > self.last_month {
            return Ok((first, last));
        }

        Ok((first.max(self.first_month), last.min(self.last_month)))
    }
}

/// Amounts in euros. Missing charges and unfiled months leave net income and its average unknown.
#[derive(FromRow)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct Indicators {
    pub months: i64,
    pub unfiled: i64,
    pub turnover: NonNegative<WidePrice>,
    pub receipts: i64,
    /// Current TTC balance of invoices issued in the selection.
    pub outstanding: NonNegative<WidePrice>,
    pub invoices: i64,
    /// Professional share less retained VAT, by purchase payment date.
    pub costs: NonNegative<WidePrice>,
    /// Shared costs excluded from an activity's income.
    pub shared: NonNegative<WidePrice>,
    pub social_contributions: Option<NonNegative<WidePrice>>,
    pub training: Option<NonNegative<WidePrice>>,
    pub versement_liberatoire: Option<NonNegative<WidePrice>>,
    pub declared: Option<WidePrice>,
    /// Social contributions divided by declared HT across filed months only.
    pub contribution_ratio: Option<WideScalar>,
    /// Number of months with all three Urssaf amounts reported.
    pub complete_months: i64,
    /// Net income for those months alone. Absent when none are complete.
    pub complete_income: Option<WidePrice>,
    pub net_income: Option<WidePrice>,
    pub monthly_average: Option<WidePrice>,
    /// Debited VAT overall, collected VAT before deductions for one activity.
    pub vat: NonNegative<WidePrice>,
    /// Debited Urssaf payments overall, reported charges for one activity.
    pub urssaf: Option<NonNegative<WidePrice>>,
    pub vat_payments: Option<i64>,
    pub urssaf_payments: Option<i64>,
}

/// Current collections alongside amounts attributable to the activity at filing.
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct ActivityFigures {
    pub activity: NonBlank,
    pub turnover: NonNegative<WidePrice>,
    /// Unknown unless the filed supporting lines reconcile to the submitted category total.
    pub declared: Option<NonNegative<WidePrice>>,
    pub social_contributions: Option<NonNegative<WidePrice>>,
    pub training: Option<NonNegative<WidePrice>>,
    pub versement_liberatoire: Option<NonNegative<WidePrice>>,
}

#[derive(FromRow)]
struct IndicatorRow {
    yearly: bool,
    period: Option<Date>,
    #[sqlx(flatten)]
    indicators: Indicators,
    activity: Option<NonBlank>,
    activity_turnover: NonNegative<WidePrice>,
    activity_declared: Option<NonNegative<WidePrice>>,
    activity_social: Option<NonNegative<WidePrice>>,
    activity_training: Option<NonNegative<WidePrice>>,
    activity_tax: Option<NonNegative<WidePrice>>,
}

#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct PeriodIndicators {
    pub period: Date,
    pub indicators: Indicators,
    pub activities: Vec<ActivityFigures>,
}

/// A return to prepare, pay or follow up. An obligation with no record yet has no identifier.
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct PendingReturn {
    pub id: Option<DeclarationId>,
    pub period: Date,
    pub authority: Authority,
    pub status: DeclarationStatus,
}

/// Outstanding work across all periods and activities.
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct PendingActions {
    pub overdue: Vec<InvoiceId>,
    pub missing_evidence: Vec<PurchaseId>,
    pub unclassified: usize,
    /// Unclassified bank movements with exactly one matching payment.
    pub suggestions: usize,
    pub declarations: Vec<PendingReturn>,
    pub missing_settings: Vec<MissingSetting>,
}

impl PendingActions {
    async fn read(connection: &mut impl Connection, current: Date, settings: &BusinessSettings) -> Result<Self, Error> {
        let mut obligations = DeclarationMonth { period: None }.obligations(current, settings)?;
        let mut declarations = Vec::new();

        for record in connection.repository::<Declaration>().fetch_all().await? {
            if record.period == current {
                obligations
                    .authorities
                    .retain(|authority| *authority != record.authority);
            }

            let pending = match record.status {
                DeclarationStatus::Preparing => record.period <= current,
                DeclarationStatus::PaymentDue => true,
                DeclarationStatus::CreditPending => !Ca3Filing::fully_carried(&record),
                DeclarationStatus::Paid | DeclarationStatus::CreditReceived | DeclarationStatus::ZeroDue => false,
            };

            if pending {
                declarations.push(PendingReturn {
                    id: Some(record.id),
                    period: record.period,
                    authority: record.authority,
                    status: record.status,
                });
            }
        }

        declarations.extend(obligations.authorities.into_iter().map(|authority| PendingReturn {
            id: None,
            period: current,
            authority,
            status: DeclarationStatus::Preparing,
        }));

        let overdue = connection
            .repository::<Invoice>()
            .fetch_all()
            .await?
            .into_iter()
            .filter(|invoice| invoice.overdue)
            .map(|invoice| invoice.id)
            .collect();

        let missing_evidence = connection
            .repository::<Purchase>()
            .find(PurchaseFilter {
                missing_evidence: Some(true),
                ..Default::default()
            })
            .await?
            .into_iter()
            .map(|purchase| purchase.id)
            .collect();

        let unclassified = connection
            .repository::<BankMovement>()
            .find(BankMovementFilter {
                unclassified: Some(true),
                ..Default::default()
            })
            .await?;

        let suggestions = BankMatches::read(connection, &unclassified)
            .await?
            .iter()
            .filter(|group| group.candidates.len() == 1)
            .map(|group| group.movements.len())
            .sum();

        Ok(Self {
            overdue,
            missing_evidence,
            unclassified: unclassified.len(),
            suggestions,
            declarations,
            missing_settings: obligations.missing_settings,
        })
    }
}

/// The selected figures and up to five latest collections, with global reminders.
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct AccountingOverview {
    pub totals: Indicators,
    pub monthly: Vec<PeriodIndicators>,
    pub yearly: Vec<PeriodIndicators>,
    pub recent: Vec<RecentReceipt>,
    pub actions: PendingActions,
}

impl<C: Connection> Handle<'_, C, AccountingOverview, AsView> {
    /// Returns one snapshot, including quiet months. Fails with [Error::InvalidValue] for an invalid
    /// year or month or a month without a year.
    pub async fn overview(mut self, filter: AccountingFilter) -> Result<AccountingOverview, Error> {
        let mut transaction = self.begin_with(IsolationLevel::RepeatableRead).await?;
        let settings = transaction.singleton::<BusinessSettings>().fetch().await?;

        let history = sqlx::query_as::<_, History>(
            "SELECT date_trunc('month', min(day)::timestamp)::date AS first_month,
                    date_trunc('month', max(day)::timestamp)::date AS last_month,
                    (date_trunc('month', current_date) - interval '1 month')::date AS last_closed_month
             FROM (SELECT current_date AS day UNION ALL SELECT $1::date
                   UNION ALL SELECT collection_date FROM receipts
                   UNION ALL SELECT payment_date FROM purchases
                   UNION ALL SELECT issue_date FROM issued_invoices WHERE cancelled_on IS NULL
                   UNION ALL SELECT period FROM monthly_returns
                   UNION ALL SELECT payment_date FROM monthly_returns) dates",
        )
        .bind(settings.business_start)
        .fetch_one(transaction.executor())
        .await?;

        let (first, last) = history.selection(&filter)?;

        let mut rows = sqlx::query_as::<_, IndicatorRow>(include_str!("../../sql/indicators.sql"))
            .bind(first)
            .bind(last)
            .bind(&filter.activity)
            .bind(settings.business_start)
            .fetch_all(transaction.executor())
            .await?
            .into_iter();

        let totals = rows.next().ok_or(Error::NotFound)?.indicators;
        let mut monthly = BTreeMap::new();
        let mut yearly = BTreeMap::new();

        for row in rows {
            let Some(period) = row.period else { continue };

            let series = if row.yearly { &mut yearly } else { &mut monthly };
            let interval = series.entry(period).or_insert_with(|| PeriodIndicators {
                period,
                indicators: row.indicators,
                activities: Vec::new(),
            });

            if let Some(activity) = row.activity {
                interval.activities.push(ActivityFigures {
                    activity,
                    turnover: row.activity_turnover,
                    declared: row.activity_declared,
                    social_contributions: row.activity_social,
                    training: row.activity_training,
                    versement_liberatoire: row.activity_tax,
                });
            }
        }

        let recent = ReceiptFilter {
            activity: filter.activity,
            from: Some(first),
            to: Some(
                last.replace_day(last.month().length(last.year()))
                    .map_err(|e| Error::InvalidValue(e.into()))?,
            ),
            ..Default::default()
        }
        .recent()
        .fetch_all(transaction.executor())
        .await?;

        let actions = PendingActions::read(&mut transaction, history.last_closed_month, &settings).await?;

        transaction.commit().await?;

        Ok(AccountingOverview {
            totals,
            monthly: monthly.into_values().collect(),
            yearly: yearly.into_values().collect(),
            recent,
            actions,
        })
    }
}
