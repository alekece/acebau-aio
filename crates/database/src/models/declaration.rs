//! Monthly returns and the book entries supporting them.

use std::collections::HashSet;

use acebau_financial::filing::FilingPreview;
use acebau_unit::{Price, WidePrice};
use sqlx::FromRow;
use time::Date;

use crate::{
    Connection, Error, Executor, Handle, Identity, IsolationLevel, ReadOnlyRepository, Record,
    handle::AsRepository,
    models::{
        ActivityCategory, BusinessSettings, FileId, FiscalCategory, PaidPurchase, PurchaseId, Receipt, ReceiptId,
        VatLiability, ca3::Preparation,
    },
    types::{NonBlank, NonNegative},
};

type ReceiptRecord = Record<Receipt>;
type DeclarationRecord = Record<Declaration>;

/// One authority's return for one month.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, sqlx::Type)]
#[sqlx(transparent)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize), serde(transparent))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct DeclarationId(pub i64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, sqlx::Type)]
#[sqlx(type_name = "authority", rename_all = "snake_case")]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "snake_case")
)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub enum Authority {
    Tva,
    Urssaf,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, sqlx::Type)]
#[sqlx(type_name = "declaration_status", rename_all = "snake_case")]
#[cfg_attr(feature = "serde", derive(serde::Serialize), serde(rename_all = "snake_case"))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub enum DeclarationStatus {
    Preparing,
    PaymentDue,
    Paid,
    ZeroDue,
    CreditPending,
    CreditReceived,
}

/// The first day of the current or an earlier month. Omit it for the current month.
#[derive(Debug)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct DeclarationMonth {
    pub period: Option<Date>,
}

impl DeclarationMonth {
    pub(crate) fn obligations(&self, current: Date, settings: &BusinessSettings) -> Result<MonthlyObligations, Error> {
        let period = self.period.unwrap_or(current);

        if period.day() != 1 || period.year() < 1 || period > current {
            return Err(Error::InvalidValue(
                "expected the first day of the current or a past month".into(),
            ));
        }

        let started = |date: Date| (date.year(), date.month()) <= (period.year(), period.month());
        let mut obligations = MonthlyObligations {
            period,
            authorities: Vec::new(),
            missing_settings: Vec::new(),
        };

        match settings.business_start {
            Some(start) if !started(start) => return Ok(obligations),
            Some(_) => obligations.authorities.push(Authority::Urssaf),
            None => obligations.missing_settings.push(MissingSetting::BusinessStart),
        }

        match settings.vat_liability {
            Some(VatLiability::From(date)) if settings.business_start.is_some() && started(date) => {
                obligations.authorities.push(Authority::Tva);
            }
            Some(_) => {}
            None => obligations.missing_settings.push(MissingSetting::VatLiability),
        }

        Ok(obligations)
    }
}

pub(crate) struct MonthlyObligations {
    period: Date,
    pub(crate) authorities: Vec<Authority>,
    pub(crate) missing_settings: Vec<MissingSetting>,
}

/// An unknown business setting that can affect which returns are due.
#[derive(Debug)]
#[cfg_attr(feature = "serde", derive(serde::Serialize), serde(rename_all = "snake_case"))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub enum MissingSetting {
    BusinessStart,
    VatLiability,
}

/// Returns after preparation, including any retained from before a change of dates.
#[derive(Debug)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct PreparedDeclarations {
    pub declarations: Vec<DeclarationRecord>,
    pub missing_settings: Vec<MissingSetting>,
}

/// A reported amount for a single official field.
#[derive(Debug, sqlx::Type)]
#[sqlx(type_name = "declared_figure")]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct DeclaredFigure {
    pub field: NonBlank,
    pub amount: Price,
}

/// Actual charges on the Urssaf return. An absent amount is unknown, even when the balance is zero.
#[derive(Debug, sqlx::Type)]
#[sqlx(type_name = "urssaf_charges")]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(deny_unknown_fields)
)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct UrssafCharges {
    /// Omit for company totals. Name an activity only for amounts expressly attributed to it.
    pub activity: Option<NonBlank>,
    pub social_contributions: Option<NonNegative<Price>>,
    pub training: Option<NonNegative<Price>>,
    pub versement_liberatoire: Option<NonNegative<Price>>,
}

impl UrssafCharges {
    fn is_empty(&self) -> bool {
        self.social_contributions.is_none() && self.training.is_none() && self.versement_liberatoire.is_none()
    }
}

/// The figures submitted to the authority. A negative balance represents a VAT credit.
#[derive(Debug)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct Filing {
    pub filing_date: Date,
    pub amount: Price,
    /// On CA3, report credit used (22), refund requested (26) and carry-forward (27)
    /// in whole euros. A negative balance includes both the refund and the carry-forward.
    pub figures: Vec<DeclaredFigure>,
    /// Omit when unknown. Supply at most one entry per activity and one company total, each with a reported amount.
    #[cfg_attr(feature = "utoipa", schema(min_items = 1))]
    pub urssaf_charges: Option<Vec<UrssafCharges>>,
}

impl Filing {
    fn validate(&self, declaration: &Declaration) -> Result<(), Error> {
        let mut fields = HashSet::new();

        if declaration.status != DeclarationStatus::Preparing
            || declaration.filing_receipt_ids.is_empty()
            || self.filing_date < declaration.period
            || (declaration.authority == Authority::Urssaf && self.amount < Price::from_euros(0))
            || !self.figures.iter().all(|figure| fields.insert(&figure.field))
        {
            return Err(Error::InvalidValue("invalid filing".into()));
        }

        if let Some(charges) = &self.urssaf_charges {
            let mut activities = HashSet::new();

            if declaration.authority != Authority::Urssaf
                || charges.is_empty()
                || charges
                    .iter()
                    .any(|entry| entry.is_empty() || !activities.insert(&entry.activity))
            {
                return Err(Error::InvalidValue("invalid Urssaf charges".into()));
            }
        }

        Ok(())
    }
}

/// The actual debit or receipt of a VAT credit.
#[derive(Debug)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize), serde(rename_all = "snake_case"))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub enum Settlement {
    Payment(Date),
    Credit(Date),
}

/// A monthly return. Each proof lists its current file first and earlier versions newest first.
#[derive(Debug, FromRow)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct Declaration {
    pub period: Date,
    pub authority: Authority,
    pub status: DeclarationStatus,
    pub filing_date: Option<Date>,
    /// Amount due, zero or a negative VAT credit. Absent before filing.
    pub amount: Option<Price>,
    pub figures: Option<Vec<DeclaredFigure>>,
    /// Company totals and any attribution reported separately. Absent without a recorded breakdown.
    pub urssaf_charges: Option<Vec<UrssafCharges>>,
    pub payment_date: Option<Date>,
    pub credit_date: Option<Date>,
    pub filing_receipt_ids: Vec<FileId>,
    pub payment_proof_ids: Vec<FileId>,
    /// Purchases deliberately left out of this return, independent of register corrections.
    pub excluded_purchases: Vec<PurchaseId>,
}

/// Only a matching receipt can prefill the return. Other uploads remain available for review.
#[derive(Debug)]
#[cfg_attr(feature = "serde", derive(serde::Serialize), serde(rename_all = "snake_case"))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub enum ReceiptPreview {
    Recognized(FilingPreview),
    Mismatch,
    Unsupported,
}

impl Declaration {
    /// Only figures from the same authority and reporting month belong on this return.
    #[must_use]
    pub fn preview_receipt(&self, preview: Option<FilingPreview>) -> ReceiptPreview {
        match preview {
            None => ReceiptPreview::Unsupported,
            Some(data) if data.period != self.period || data.is_ca3() != (self.authority == Authority::Tva) => {
                ReceiptPreview::Mismatch
            }
            Some(data) => ReceiptPreview::Recognized(data),
        }
    }
}

impl Identity for Declaration {
    type Id = DeclarationId;
    const TABLE: &'static str = "declarations";
    const ORDER_BY: &'static str = "period DESC, authority";
}

impl<C: Connection> ReadOnlyRepository<Declaration> for C {
    type Filter = Option<Date>;

    async fn find(&mut self, period: Self::Filter) -> Result<Vec<DeclarationRecord>, Error> {
        Ok(sqlx::query_as(
            "SELECT * FROM declarations WHERE $1::date IS NULL OR period = $1 ORDER BY period DESC, authority",
        )
        .bind(period)
        .fetch_all(self.executor())
        .await?)
    }
}

/// A purchase as it stood when its VAT was claimed.
#[derive(Debug, FromRow)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct Deduction {
    pub id: PurchaseId,
    #[sqlx(flatten)]
    pub payment: PaidPurchase,
}

/// Exact turnover in euros excluding VAT collected for one activity, with its supporting receipts.
#[derive(Debug, sqlx::Type)]
#[sqlx(type_name = "activity_turnover")]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct ActivityTurnover {
    pub activity: NonBlank,
    pub net: NonNegative<WidePrice>,
    pub receipt_ids: Vec<ReceiptId>,
}

/// Exact Urssaf turnover in euros excluding VAT. Activities without a category form a separate group for review.
#[derive(Debug, FromRow)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct CategoryTurnover {
    #[cfg_attr(feature = "utoipa", schema(required))]
    pub category: Option<FiscalCategory>,
    pub net: NonNegative<WidePrice>,
    pub activities: Vec<ActivityTurnover>,
}

/// Collections and deductions contributing to a return.
#[derive(Debug)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct SupportingLines {
    pub receipts: Vec<ReceiptRecord>,
    pub purchases: Vec<Deduction>,
    /// Empty without collections. Absent for TVA and filings made before categories were recorded.
    pub urssaf: Option<Vec<CategoryTurnover>>,
    /// Total collected HT including unassigned activities, for the Urssaf return.
    pub collected_net: Option<WidePrice>,
    /// Categories configured for this period, including those without receipts.
    pub fiscal_categories: Vec<FiscalCategory>,
}

#[derive(Debug, FromRow)]
struct Entries {
    receipt_entries: Vec<i64>,
    purchase_entries: Vec<i64>,
    activity_categories: Option<Vec<ActivityCategory>>,
}

impl Entries {
    fn changed_since(&self, filed: &Self) -> bool {
        self.receipt_entries != filed.receipt_entries
            || self.purchase_entries != filed.purchase_entries
            || (filed.activity_categories.is_some() && self.activity_categories != filed.activity_categories)
    }

    async fn lines(self, connection: &mut impl Connection) -> Result<SupportingLines, Error> {
        let receipts = sqlx::query_as("SELECT * FROM receipt_entries WHERE entry_id = ANY($1) ORDER BY id")
            .bind(&self.receipt_entries)
            .fetch_all(connection.executor())
            .await?;

        let purchases = sqlx::query_as("SELECT * FROM purchase_entries WHERE entry_id = ANY($1) ORDER BY id")
            .bind(&self.purchase_entries)
            .fetch_all(connection.executor())
            .await?;

        let mut fiscal_categories = Vec::new();
        let collected_net = if let Some(categories) = &self.activity_categories {
            for category in categories.iter().filter_map(|item| item.category) {
                if !fiscal_categories.contains(&category) {
                    fiscal_categories.push(category);
                }
            }

            Some(
                sqlx::query_scalar("SELECT coalesce(sum(net),0)::text FROM receipt_entries WHERE entry_id = ANY($1)")
                    .bind(&self.receipt_entries)
                    .fetch_one(connection.executor())
                    .await?,
            )
        } else {
            None
        };

        let urssaf = match self.activity_categories {
            Some(categories) => Some(
                sqlx::query_as(
                    "SELECT category, sum(net)::text AS net,
                            array_agg(ROW(activity, net::text, receipt_ids)::activity_turnover ORDER BY activity) AS activities
                     FROM (
                         SELECT activity, sum(net) AS net, array_agg(id ORDER BY id) AS receipt_ids
                         FROM receipt_entries WHERE entry_id = ANY($1)
                         GROUP BY activity
                     ) collections
                     LEFT JOIN unnest($2::activity_categories[]) USING (activity)
                     GROUP BY category ORDER BY category",
                )
                .bind(&self.receipt_entries)
                .bind(categories)
                .fetch_all(connection.executor())
                .await?,
            ),
            None => None,
        };

        Ok(SupportingLines {
            receipts,
            purchases,
            urssaf,
            collected_net,
            fiscal_categories,
        })
    }
}

/// Filed lines remain unchanged when the books are corrected.
#[derive(Debug)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct DeclarationDetail {
    pub declaration: DeclarationRecord,
    pub filed: Option<SupportingLines>,
    pub current: SupportingLines,
    pub sources_changed: bool,
}

impl<C: Connection> Handle<'_, C, Declaration, AsRepository> {
    /// Prepares applicable returns without changing existing ones. Lists all returns when
    /// the period is omitted, otherwise only that month's. Fails with [Error::InvalidValue]
    /// unless the period is the first day of the current or an earlier month from year one.
    pub async fn prepare(mut self, month: DeclarationMonth) -> Result<PreparedDeclarations, Error> {
        let mut transaction = self.begin_with(IsolationLevel::RepeatableRead).await?;

        let current: Date = sqlx::query_scalar("SELECT date_trunc('month', current_date)::date")
            .fetch_one(transaction.executor())
            .await?;

        let settings = transaction.singleton::<BusinessSettings>().fetch().await?;
        let obligations = month.obligations(current, &settings)?;

        sqlx::query(
            "INSERT INTO monthly_returns (period, authority)
             SELECT $1, unnest($2::authority[]) ON CONFLICT (period, authority) DO NOTHING",
        )
        .bind(obligations.period)
        .bind(obligations.authorities)
        .execute(transaction.executor())
        .await?;

        let declarations = transaction.repository::<Declaration>().find(month.period).await?;

        transaction.commit().await?;

        Ok(PreparedDeclarations {
            declarations,
            missing_settings: obligations.missing_settings,
        })
    }

    /// Preserves the declared amounts and supporting lines. Fails with [Error::NotFound] for an
    /// unknown return or [Error::InvalidValue] for a missing filing receipt, duplicate or early filing,
    /// repeated field, Urssaf credit, charges on a TVA return or empty or repeated charge entries.
    pub async fn file(mut self, id: DeclarationId, filing: Filing) -> Result<DeclarationRecord, Error> {
        let mut transaction = self.begin_with(IsolationLevel::Serializable).await?;
        let declaration = transaction.repository::<Declaration>().fetch_by_id(id).await?;

        filing.validate(&declaration)?;

        let preparation = match declaration.authority {
            Authority::Urssaf => None,
            Authority::Tva => Some(Preparation::new(&mut transaction, &declaration, Some(filing.filing_date)).await?),
        };

        sqlx::query(
            "UPDATE monthly_returns r SET filing_date = $2, amount = $3, figures = $4,
                     receipt_entries = s.receipt_entries, purchase_entries = s.purchase_entries,
                     activity_categories = s.activity_categories, urssaf_charges = $5,
                     deduction_entries = ca3_deducted_entries($6, $4), ca3 = $7
                     FROM declaration_sources s WHERE r.id = $1 AND s.id = r.id",
        )
        .bind(id)
        .bind(filing.filing_date)
        .bind(filing.amount)
        .bind(filing.figures)
        .bind(filing.urssaf_charges)
        .bind(preparation.as_ref().and_then(Preparation::deductions))
        .bind(preparation.as_ref().map(|p| &p.calculation))
        .execute(transaction.executor())
        .await?;

        declaration.defer_excluded_purchases(&mut transaction).await?;

        let record = transaction.repository::<Declaration>().fetch_by_id(id).await?;

        transaction.commit().await?;

        Ok(record)
    }

    /// Confirms a debit or VAT credit. Fails with [Error::NotFound] for an unknown return or
    /// [Error::InvalidValue] when no such balance is open or the settlement predates filing.
    pub async fn settle(mut self, id: DeclarationId, settlement: Settlement) -> Result<DeclarationRecord, Error> {
        let mut transaction = self.begin_with(IsolationLevel::RepeatableRead).await?;
        let declaration = transaction.repository::<Declaration>().fetch_by_id(id).await?;

        let (payment, credit) = match (declaration.status, settlement) {
            (DeclarationStatus::PaymentDue, Settlement::Payment(date)) if Some(date) >= declaration.filing_date => {
                (Some(date), None)
            }
            (DeclarationStatus::CreditPending, Settlement::Credit(date)) if Some(date) >= declaration.filing_date => {
                (None, Some(date))
            }
            _ => return Err(Error::InvalidValue("invalid settlement".into())),
        };

        sqlx::query("UPDATE monthly_returns SET payment_date = $2, credit_date = $3 WHERE id = $1")
            .bind(id)
            .bind(payment)
            .bind(credit)
            .execute(transaction.executor())
            .await?;

        let record = transaction.repository::<Declaration>().fetch_by_id(id).await?;

        transaction.commit().await?;

        Ok(record)
    }

    /// Compares the filed lines with the books. Fails with [Error::NotFound] for an unknown return.
    pub async fn detail(mut self, id: DeclarationId) -> Result<DeclarationDetail, Error> {
        let mut transaction = self.begin_with(IsolationLevel::RepeatableRead).await?;
        let declaration = transaction.repository::<Declaration>().fetch_by_id(id).await?;

        // Drafts also show configured categories with no collections. A filed comparison
        // only uses the categories of activities that actually supplied a receipt.
        let current = sqlx::query_as::<_, Entries>(
            "SELECT receipt_entries, purchase_entries,
                    CASE WHEN $2 AND activity_categories IS NOT NULL
                         THEN ARRAY(SELECT a FROM activity_categories a ORDER BY activity)
                         ELSE activity_categories END AS activity_categories
             FROM declaration_sources WHERE id = $1",
        )
        .bind(id)
        .bind(declaration.status == DeclarationStatus::Preparing)
        .fetch_one(transaction.executor())
        .await?;

        let filed =
            sqlx::query_as::<_, Entries>("SELECT * FROM monthly_returns WHERE id = $1 AND filing_date IS NOT NULL")
                .bind(id)
                .fetch_optional(transaction.executor())
                .await?;

        let sources_changed = filed.as_ref().is_some_and(|entries| current.changed_since(entries));

        let filed = match filed {
            Some(entries) => Some(entries.lines(&mut transaction).await?),
            None => None,
        };

        let current = current.lines(&mut transaction).await?;

        transaction.commit().await?;

        Ok(DeclarationDetail {
            declaration,
            filed,
            current,
            sources_changed,
        })
    }
}

#[cfg(test)]
mod tests {
    use time::{Date, Month};

    use super::{Authority, BusinessSettings, DeclarationMonth, MissingSetting, VatLiability};

    #[test]
    fn declarations_need_a_business_start_even_with_a_known_vat_date() {
        let current = Date::from_calendar_date(2025, Month::January, 1).unwrap();
        let month = DeclarationMonth { period: None };
        let settings = BusinessSettings {
            vat_liability: Some(VatLiability::From(current)),
            ..Default::default()
        };

        let unknown = month.obligations(current, &settings).unwrap();

        assert!(unknown.authorities.is_empty());
        assert!(matches!(
            unknown.missing_settings.as_slice(),
            [MissingSetting::BusinessStart]
        ));

        let settings = BusinessSettings {
            business_start: Some(Date::from_calendar_date(2025, Month::January, 31).unwrap()),
            ..settings
        };

        let known = month.obligations(current, &settings).unwrap();

        assert_eq!(known.authorities, [Authority::Urssaf, Authority::Tva]);
        assert!(known.missing_settings.is_empty());
    }
}
