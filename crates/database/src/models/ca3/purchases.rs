use std::collections::BTreeSet;

use acebau_unit::WidePrice;
#[cfg(feature = "serde")]
use serde::Serialize;
use sqlx::{FromRow, types::Text};
use time::{Date, Month};

use super::FORM_YEARS;
use crate::{
    Connection, Error, Executor, Handle, IsolationLevel,
    handle::AsRepository,
    models::{
        Authority, BusinessSettings, Declaration, DeclarationId, FileId, PaidPurchase, Purchase, PurchaseCorrection,
        PurchaseFilter, PurchaseId, VatBox, VatLiability,
    },
    types::{NonBlank, Percentage},
};

/// Exact invoiced and retained VAT on one version of a purchase.
/// The original filing date identifies an omission on a previous return.
#[derive(Debug, sqlx::Type)]
#[sqlx(type_name = "ca3_purchase_line")]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct Ca3PurchaseLine {
    pub purchase_id: PurchaseId,
    pub entry_id: i64,
    pub evidence_id: FileId,
    pub payment_date: Date,
    pub original_month: Date,
    pub original_filing_date: Option<Date>,
    pub vat_box: VatBox,
    pub catch_up_reason: Option<NonBlank>,
    pub vat: WidePrice,
    #[cfg_attr(feature = "serde", serde(serialize_with = "Percentage::serialize"))]
    #[cfg_attr(feature = "utoipa", schema(value_type = Percentage))]
    pub professional_share: Text<Percentage>,
    pub retained_vat: WidePrice,
}

/// Exact deductible VAT in euros. Shared costs have no activity.
#[derive(Debug, sqlx::Type)]
#[sqlx(type_name = "ca3_purchase_activity")]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct Ca3PurchaseActivity {
    #[cfg_attr(feature = "utoipa", schema(required))]
    pub activity: Option<NonBlank>,
    pub vat: WidePrice,
    pub lines: Vec<Ca3PurchaseLine>,
}

#[derive(Debug, Clone, Copy, sqlx::Type)]
#[sqlx(type_name = "text")]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub enum Ca3PurchaseBox {
    #[sqlx(rename = "19")]
    #[cfg_attr(feature = "serde", serde(rename = "19"))]
    Equipment,
    #[sqlx(rename = "20")]
    #[cfg_attr(feature = "serde", serde(rename = "20"))]
    Other,
    #[sqlx(rename = "21")]
    #[cfg_attr(feature = "serde", serde(rename = "21"))]
    Omission,
}

/// The company's deductible VAT for one box, rounded to whole euros.
#[derive(Debug, sqlx::Type)]
#[sqlx(type_name = "ca3_purchase_field")]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct Ca3PurchaseField {
    pub field: Ca3PurchaseBox,
    pub amount: WidePrice,
    pub activities: Vec<Ca3PurchaseActivity>,
}

#[derive(Debug)]
#[cfg_attr(feature = "serde", derive(Serialize), serde(rename_all = "snake_case"))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub enum Ca3PurchaseIssue {
    Pending,
    MissingEvidence,
    MissingInvoiceDate,
    AlreadyClaimed(Date),
    UncertainClaim(Date),
    UnconfirmedLiability,
    UnsupportedPeriod,
    UnconfirmedOmission,
    ExpiredOmission,
    LateInvoice,
}

#[derive(Debug)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct UnresolvedPurchase {
    pub purchase_id: PurchaseId,
    pub entry_id: i64,
    pub issue: Ca3PurchaseIssue,
}

#[derive(FromRow)]
struct Candidate {
    id: PurchaseId,
    entry_id: i64,
    evidence_id: Option<FileId>,
    issue_date: Option<Date>,
    payment_date: Date,
    original_month: Option<Date>,
    deduction_month: Option<Date>,
    original_filing_date: Option<Date>,
    claimed_in: Option<Date>,
    confirmed: Option<bool>,
}

impl Candidate {
    fn issue(&self, liability: Option<VatLiability>, filing: Date) -> Option<Ca3PurchaseIssue> {
        let (Some(original), Some(deduction)) = (self.original_month, self.deduction_month) else {
            return Some(Ca3PurchaseIssue::Pending);
        };

        if let Some(period) = self.claimed_in {
            return Some(match self.confirmed {
                Some(true) => Ca3PurchaseIssue::AlreadyClaimed(period),
                _ => Ca3PurchaseIssue::UncertainClaim(period),
            });
        }

        if !FORM_YEARS.contains(&deduction.year()) || !FORM_YEARS.contains(&original.year()) {
            return Some(Ca3PurchaseIssue::UnsupportedPeriod);
        }

        let Some(VatLiability::From(start)) = liability else {
            return Some(Ca3PurchaseIssue::UnconfirmedLiability);
        };

        if start > original
            && ((start.year(), start.month()) != (original.year(), original.month())
                || self.issue_date.is_some_and(|date| date < start)
                || self.payment_date < start)
        {
            return Some(Ca3PurchaseIssue::UnconfirmedLiability);
        }

        if self.evidence_id.is_none() {
            return Some(Ca3PurchaseIssue::MissingEvidence);
        }

        if self.issue_date.is_none() && (start > original || original < deduction) {
            return Some(Ca3PurchaseIssue::MissingInvoiceDate);
        }

        if self.issue_date.is_some_and(|date| date > filing) {
            return Some(Ca3PurchaseIssue::LateInvoice);
        }

        if original < deduction {
            if self
                .original_filing_date
                .is_none_or(|date| date >= filing || self.issue_date.is_some_and(|issued| date < issued))
            {
                return Some(Ca3PurchaseIssue::UnconfirmedOmission);
            }

            // CGI, annexe II, art. 208 and BOI-TVA-DED-40-20 § 50. A later invoice
            // cannot restart the deadline running from the supplier's tax point.
            if filing.to_calendar_date() >= (original.year() + 2, Month::December, 31) {
                return Some(Ca3PurchaseIssue::ExpiredOmission);
            }
        }

        None
    }
}

/// Monthly deductions from the register. The total sums the rounded fields and
/// excludes purchases awaiting review. It is absent outside verified form years.
#[derive(Debug)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct Ca3Purchases {
    pub period: Date,
    pub fields: Vec<Ca3PurchaseField>,
    #[cfg_attr(feature = "utoipa", schema(required))]
    pub deductible_vat: Option<WidePrice>,
    pub review: Vec<UnresolvedPurchase>,
}

impl Ca3Purchases {
    pub(super) async fn prepare(
        connection: &mut impl Connection,
        declaration: &Declaration,
        filing_date: Option<Date>,
        liability: Option<VatLiability>,
    ) -> Result<Self, Error> {
        let period = declaration.period;
        let filing = sqlx::query_scalar(
            "SELECT coalesce($1::date, greatest(current_date, ($2::date + interval '1 month')::date))",
        )
        .bind(filing_date)
        .bind(period)
        .fetch_one(connection.executor())
        .await?;

        let candidates = sqlx::query_as::<_, Candidate>(
            "SELECT id, entry_id, evidence_id, issue_date, payment_date, original_month, deduction_month,
                    original_filing_date, claimed_in, confirmed
             FROM ca3_purchases WHERE deduction_month = $1 OR
             (vat_status = 'pending' AND vat IS NOT NULL AND least(original_month, payment_date, issue_date) < $1::date + interval '1 month')
             ORDER BY id",
        )
        .bind(period)
        .fetch_all(connection.executor())
        .await?;

        let mut accepted = Vec::new();
        let mut review = Vec::new();

        for candidate in candidates {
            if declaration.excluded_purchases.contains(&candidate.id) {
                continue;
            }

            match candidate.issue(liability, filing) {
                Some(issue) => review.push(UnresolvedPurchase {
                    purchase_id: candidate.id,
                    entry_id: candidate.entry_id,
                    issue,
                }),
                None => accepted.push(candidate.entry_id),
            }
        }

        let (fields, total): (Vec<Ca3PurchaseField>, WidePrice) = sqlx::query_as(
            "WITH activities AS (
                SELECT CASE WHEN catch_up_reason IS NULL THEN vat_box::text ELSE '21' END AS field,
                       activity, sum(retained_vat) AS vat,
                       array_agg(ROW(id, entry_id, evidence_id, payment_date, original_month, original_filing_date,
                                 vat_box, catch_up_reason, vat::text, professional_share::text, retained_vat::text)
                                 ::ca3_purchase_line ORDER BY id) AS lines
                FROM ca3_purchases WHERE entry_id = ANY($1)
                GROUP BY field, activity
            ), fields AS (
                SELECT field, round(sum(vat)) AS amount,
                       array_agg(ROW(activity, vat::text, lines)::ca3_purchase_activity ORDER BY activity) AS activities
                FROM activities GROUP BY field
            )
            SELECT coalesce(array_agg(ROW(field, amount::text, activities)::ca3_purchase_field ORDER BY field), '{}'),
                   coalesce(sum(amount), 0)::text FROM fields",
        )
        .bind(accepted)
        .fetch_one(connection.executor())
        .await?;

        Ok(Self {
            period,
            fields,
            deductible_vat: FORM_YEARS.contains(&period.year()).then_some(total),
            review,
        })
    }
}

impl Declaration {
    /// Carries unclaimed purchases left out at filing to the next open period.
    pub(in crate::models) async fn defer_excluded_purchases(
        &self,
        connection: &mut impl Connection,
    ) -> Result<(), Error> {
        if self.excluded_purchases.is_empty() {
            return Ok(());
        }

        let purchases = connection
            .repository::<Purchase>()
            .find(PurchaseFilter {
                ids: Some(self.excluded_purchases.clone()),
                deduction_month: Some(self.period),
                ..Default::default()
            })
            .await?;
        let next = PaidPurchase::first_open_month(connection, self.period).await?;

        for record in purchases {
            if record.claimed_month.is_some() {
                continue;
            }

            let mut purchase = record.data.payment;
            let reason = NonBlank::new("Deferred at filing")?;

            purchase.deduction_month = Some(next);
            purchase.catch_up_reason.get_or_insert_with(|| reason.clone());
            connection
                .repository::<Purchase>()
                .correct(record.id, &PurchaseCorrection { reason, purchase })
                .await?;
        }

        Ok(())
    }
}

/// Purchases to omit from this draft or previously omitted purchases to consider again.
#[derive(Debug)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize), serde(rename_all = "snake_case"))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub enum Ca3Selection {
    Exclude(Vec<PurchaseId>),
    Restore(Vec<PurchaseId>),
}

impl<C: Connection> Handle<'_, C, Declaration, AsRepository> {
    /// Updates the draft in one operation. Fails with [Error::NotFound] for a missing
    /// return or another authority, and [Error::InvalidValue] after filing or when
    /// the selection is empty or contains an unavailable purchase.
    pub async fn select_purchases(mut self, id: DeclarationId, selection: Ca3Selection) -> Result<(), Error> {
        let mut transaction = self.begin_with(IsolationLevel::Serializable).await?;
        let declaration = transaction.repository::<Declaration>().fetch_by_id(id).await?;

        if declaration.authority != Authority::Tva {
            return Err(Error::NotFound);
        }
        if declaration.filing_date.is_some() {
            return Err(Error::InvalidValue("already filed".into()));
        }

        let mut excluded = declaration.excluded_purchases.iter().copied().collect::<BTreeSet<_>>();
        let valid = match selection {
            Ca3Selection::Exclude(ids) => {
                let settings = transaction.singleton::<BusinessSettings>().fetch().await?;
                let eligible =
                    Ca3Purchases::prepare(&mut transaction, &declaration, None, settings.vat_liability).await?;
                let proposed = eligible
                    .fields
                    .iter()
                    .flat_map(|field| &field.activities)
                    .flat_map(|activity| &activity.lines)
                    .map(|line| line.purchase_id)
                    .collect::<BTreeSet<_>>();

                !ids.is_empty() && ids.into_iter().all(|id| proposed.contains(&id) && excluded.insert(id))
            }
            Ca3Selection::Restore(ids) => !ids.is_empty() && ids.iter().all(|id| excluded.remove(id)),
        };

        if !valid {
            return Err(Error::InvalidValue("invalid purchase selection".into()));
        }

        sqlx::query("UPDATE monthly_returns SET excluded_purchases = $2 WHERE id = $1")
            .bind(id)
            .bind(excluded.into_iter().collect::<Vec<_>>())
            .execute(transaction.executor())
            .await?;
        transaction.commit().await?;

        Ok(())
    }

    /// Prepares current deductions without changing filed amounts.
    /// Fails with [Error::NotFound] for another authority or a missing return.
    pub async fn purchases(mut self, id: DeclarationId) -> Result<Ca3Purchases, Error> {
        let mut transaction = self.begin_with(IsolationLevel::RepeatableRead).await?;
        let declaration = transaction.repository::<Declaration>().fetch_by_id(id).await?;

        if declaration.authority != Authority::Tva {
            return Err(Error::NotFound);
        }

        let settings = transaction.singleton::<BusinessSettings>().fetch().await?;

        let purchases = Ca3Purchases::prepare(
            &mut transaction,
            &declaration,
            declaration.filing_date,
            settings.vat_liability,
        )
        .await?;

        transaction.commit().await?;

        Ok(purchases)
    }
}
