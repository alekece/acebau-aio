//! Monthly sales and deductions on the French 3310-CA3-SD return.

mod calculation;
mod purchases;

use std::ops::RangeInclusive;

use acebau_unit::WidePrice;
pub(super) use calculation::Preparation;
pub use calculation::{
    Ca3, Ca3Calculation, Ca3CreditBox, Ca3Estimate, Ca3Field, Ca3Filing, Ca3FilingWarning, Ca3SaleInput, Ca3SaleIssue,
    Ca3SaleIssueKind, Ca3Unit, Ca3Warning,
};
pub use purchases::{
    Ca3PurchaseActivity, Ca3PurchaseBox, Ca3PurchaseField, Ca3PurchaseIssue, Ca3PurchaseLine, Ca3Purchases,
    Ca3Selection, UnresolvedPurchase,
};
#[cfg(feature = "serde")]
use serde::Serialize;
use sqlx::FromRow;
use time::Date;

use crate::{
    Connection, Error, Handle, IsolationLevel, Record,
    handle::AsRepository,
    models::{Authority, Declaration, DeclarationId, FileId, ReceiptId, Sale, SaleReview, SaleSource},
    types::NonBlank,
};

const FORM_YEARS: RangeInclusive<i32> = 2024..=2026;

/// Invoice totals and original supporting a sale when the return was prepared.
#[derive(Debug, sqlx::Type)]
#[sqlx(type_name = "ca3_invoice")]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct Ca3Invoice {
    pub reference: NonBlank,
    pub customer: NonBlank,
    pub net: WidePrice,
    pub vat: WidePrice,
    pub original_id: Option<FileId>,
}

/// One tax point, in exact euros. The receipt identifies a collection or advance.
/// The balance belongs to the sale itself.
#[derive(Debug, sqlx::Type)]
#[sqlx(type_name = "ca3_line")]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct Ca3Line {
    pub source: SaleSource,
    pub receipt_id: Option<ReceiptId>,
    pub tax_date: Date,
    pub net: WidePrice,
    pub vat: WidePrice,
}

/// Exact amounts for one activity before fiscal rounding.
#[derive(Debug, sqlx::Type)]
#[sqlx(type_name = "ca3_activity")]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct Ca3Activity {
    pub activity: NonBlank,
    pub net: WidePrice,
    pub vat: WidePrice,
    pub lines: Vec<Ca3Line>,
}

#[derive(Debug, Clone, Copy, sqlx::Type)]
#[sqlx(type_name = "text")]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub enum Ca3SalesBox {
    A1,
    #[sqlx(rename = "08")]
    #[cfg_attr(feature = "serde", serde(rename = "08"))]
    StandardRate,
    E2,
    F2,
}

/// The company's HT base in whole euros. Only 08 has a corresponding VAT charge.
#[derive(Debug, FromRow, sqlx::Type)]
#[sqlx(type_name = "ca3_sales_field")]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct Ca3SalesField {
    pub field: Ca3SalesBox,
    pub amount: WidePrice,
    pub vat: Option<WidePrice>,
    pub activities: Vec<Ca3Activity>,
}

#[derive(Debug)]
#[cfg_attr(feature = "serde", derive(Serialize), serde(rename_all = "snake_case"))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub enum Ca3SalesIssue {
    Facts(SaleReview),
    CreditNote,
    UnconfirmedRate,
    ConflictingDate,
    MissingInvoiceDate,
    BeforeLiability,
    UnsupportedPeriod,
}

#[derive(Debug)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct UnresolvedSale {
    pub source: SaleSource,
    pub issue: Ca3SalesIssue,
}

#[derive(FromRow)]
struct Candidate {
    #[sqlx(flatten)]
    sale: Record<Sale>,
    credited: bool,
    standard_rate: bool,
    conflicting_date: bool,
    missing_invoice_date: bool,
    before_liability: bool,
    receipt_entries: Vec<i64>,
    invoice: Option<Ca3Invoice>,
}

impl Candidate {
    fn issue(&self) -> Option<Ca3SalesIssue> {
        match self.sale.review {
            _ if self.credited => Some(Ca3SalesIssue::CreditNote),
            SaleReview::Documented if self.missing_invoice_date => Some(Ca3SalesIssue::MissingInvoiceDate),
            SaleReview::Documented if self.conflicting_date => Some(Ca3SalesIssue::ConflictingDate),
            SaleReview::Documented if self.before_liability => Some(Ca3SalesIssue::BeforeLiability),
            SaleReview::Documented if self.sale.facts.zero_vat_reason.is_none() && !self.standard_rate => {
                Some(Ca3SalesIssue::UnconfirmedRate)
            }
            SaleReview::Documented => None,
            review => Some(Ca3SalesIssue::Facts(review)),
        }
    }
}

/// Current monthly CA3 sales. VAT due covers accepted lines only and is absent outside
/// the verified form years. Resolve the review list before relying on the total.
#[derive(Debug)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct Ca3Sales {
    pub period: Date,
    pub fields: Vec<Ca3SalesField>,
    #[cfg_attr(feature = "utoipa", schema(required))]
    pub vat_due: Option<WidePrice>,
    pub review: Vec<UnresolvedSale>,
    #[cfg_attr(feature = "serde", serde(skip))]
    #[cfg_attr(feature = "utoipa", schema(ignore))]
    inputs: Vec<Ca3SaleInput>,
}

impl Ca3Sales {
    async fn prepare(connection: &mut impl Connection, period: Date) -> Result<Self, Error> {
        let supported = FORM_YEARS.contains(&period.year());

        let candidates = sqlx::query_as::<_, Candidate>(
            "SELECT id, vat, sale_date, supply, service_timing, debit_date, zero_vat_reason, evidence,
                    vat_exempt, vat_start, cardinality(credits) > 0 AS credited,
                    standard_rate AND bool_and(receipt_id IS NULL OR ca3_standard_rate(net, collected_vat)) AS standard_rate,
                    bool_or(vat_date IS NOT NULL AND vat_date IS DISTINCT FROM tax_date) AS conflicting_date,
                    zero_vat_reason IS NOT DISTINCT FROM 'intra_community_supply'
                        AND balance_date IS NULL AS missing_invoice_date,
                    coalesce(bool_or(least(balance_date, tax_date) < vat_start), false) AS before_liability,
                    coalesce(array_agg(DISTINCT entry_id ORDER BY entry_id) FILTER (WHERE entry_id IS NOT NULL),
                             '{}'::bigint[]) AS receipt_entries,
                    (SELECT ROW(i.reference, i.customer, i.net::text, i.vat::text,
                        (SELECT max(file_id) FROM financial_documents
                         WHERE purpose = 'sales_invoice' AND record_id = i.id))::ca3_invoice
                     FROM issued_invoices i WHERE i.id = (sale_tax_points.id).invoice_id) AS invoice
             FROM sale_tax_points
             GROUP BY id, vat, sale_date, supply, service_timing, debit_date, zero_vat_reason, evidence,
                      vat_exempt, vat_start, credits, standard_rate, balance_date
             HAVING bool_or(EXISTS (SELECT FROM unnest(credits || ARRAY[issued, sale_date, debit_date,
                          collection_date, vat_date, tax_date, coalesce(balance_date, invoice_deadline)]) d
                          WHERE date_trunc('month', d::timestamp) = $1::date))
             ORDER BY id",
        )
        .bind(period)
        .fetch_all(connection.executor())
        .await?;

        let mut inputs = Vec::new();
        let mut accepted = Vec::new();
        let mut review = Vec::new();

        for candidate in candidates
            .into_iter()
            .filter(|candidate| candidate.sale.review != SaleReview::OutsideLiability)
        {
            let source = candidate.sale.id;

            let issue = candidate
                .issue()
                .or_else(|| (!supported).then_some(Ca3SalesIssue::UnsupportedPeriod));

            inputs.push(Ca3SaleInput {
                source,
                facts: candidate.sale.data.facts,
                issue: issue.as_ref().map(Into::into),
                receipt_entries: candidate.receipt_entries,
                invoice: candidate.invoice,
            });

            match issue {
                Some(issue) => review.push(UnresolvedSale { source, issue }),
                None => accepted.push(source),
            }
        }

        let fields = sqlx::query_as::<_, Ca3SalesField>(
            "WITH activities AS (
                SELECT field, activity, sum(net) AS net, sum(vat) AS vat,
                       array_agg(ROW(id, receipt_id, tax_date, net::text, vat::text)::ca3_line
                                 ORDER BY tax_date, id, receipt_id) AS lines
                FROM ca3_events
                CROSS JOIN LATERAL unnest(CASE
                    WHEN zero_vat_reason = 'intra_community_supply' THEN ARRAY['F2']
                    WHEN zero_vat_reason = 'service_outside_france' THEN ARRAY['E2']
                    WHEN zero_vat_reason IS NULL THEN ARRAY['A1','08'] END) field
                WHERE id = ANY($1) AND date_trunc('month', tax_date::timestamp) = $2::date AND net > 0
                GROUP BY field, activity
            )
            SELECT field, round(sum(net))::text AS amount,
                   CASE WHEN field = '08' THEN round(sum(vat))::text END AS vat,
                   array_agg(ROW(activity, net::text, vat::text, lines)::ca3_activity ORDER BY activity) AS activities
            FROM activities GROUP BY field ORDER BY array_position(ARRAY['A1','08','F2','E2'], field)",
        )
        .bind(accepted)
        .bind(period)
        .fetch_all(connection.executor())
        .await?;

        let vat_due = supported.then(|| fields.iter().find_map(|field| field.vat.clone()).unwrap_or_default());

        Ok(Self {
            period,
            fields,
            inputs,
            vat_due,
            review,
        })
    }
}

impl<C: Connection> Handle<'_, C, Declaration, AsRepository> {
    /// Prepares the current sales for a TVA return without changing filed amounts.
    /// Fails with [Error::NotFound] for another authority or a missing return.
    pub async fn sales(mut self, id: DeclarationId) -> Result<Ca3Sales, Error> {
        let mut transaction = self.begin_with(IsolationLevel::RepeatableRead).await?;
        let declaration = transaction.repository::<Declaration>().fetch_by_id(id).await?;

        if declaration.authority != Authority::Tva {
            return Err(Error::NotFound);
        }

        let sales = Ca3Sales::prepare(&mut transaction, declaration.period).await?;

        transaction.commit().await?;

        Ok(sales)
    }
}
