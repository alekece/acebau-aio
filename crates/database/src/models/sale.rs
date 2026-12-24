//! The supply behind an invoice or standalone collection.

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, Row, postgres::PgRow};
use struct_patch::Patch;
use time::Date;

use crate::{
    Connection, Error, Executor, Handle, Identity, IsolationLevel, ReadOnlyRepository, Record,
    handle::AsRepository,
    models::{InvoiceId, ReceiptId, VatLiability},
    types::NonBlank,
};

/// An invoice or a standalone receipt. A payment shares its invoice's sale.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, sqlx::Type)]
#[sqlx(type_name = "sale_source")]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct SaleSource {
    invoice_id: Option<InvoiceId>,
    receipt_id: Option<ReceiptId>,
}

impl From<InvoiceId> for SaleSource {
    fn from(id: InvoiceId) -> Self {
        Self {
            invoice_id: Some(id),
            receipt_id: None,
        }
    }
}

impl From<ReceiptId> for SaleSource {
    fn from(id: ReceiptId) -> Self {
        Self {
            invoice_id: None,
            receipt_id: Some(id),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, sqlx::Type)]
#[sqlx(type_name = "supply", rename_all = "snake_case")]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "snake_case"))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub enum Supply {
    Goods,
    Services,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, sqlx::Type)]
#[sqlx(type_name = "service_vat_timing", rename_all = "snake_case")]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "snake_case"))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub enum ServiceVatTiming {
    Collection,
    Debits,
}

/// The documented reason for omitting VAT. Other reasons still need review.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, sqlx::Type)]
#[sqlx(type_name = "zero_vat_reason", rename_all = "snake_case")]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "snake_case"))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub enum ZeroVatReason {
    IntraCommunitySupply,
    ServiceOutsideFrance,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, sqlx::Type)]
#[sqlx(type_name = "sale_vat", rename_all = "snake_case")]
enum SaleVat {
    Charged,
    Zero,
    Mixed,
}

/// Confirmed facts only. Null leaves a fact unknown.
#[derive(Debug, PartialEq, Eq, FromRow, Patch, sqlx::Type)]
#[sqlx(type_name = "ca3_sale_facts")]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
#[patch(attribute(cfg_attr(feature = "serde", serde_with::apply(
    Option<Option<_>> => #[serde(default, with = "::serde_with::rust::double_option")],
))))]
#[patch(attribute(cfg_attr(feature = "utoipa", serde_with::apply(
    Option<Option<_>> => #[schema(nullable = true)],
))))]
#[patch(attribute(derive(Debug, Default)))]
#[patch(attribute(cfg_attr(feature = "serde", derive(Deserialize), serde(deny_unknown_fields))))]
#[patch(attribute(cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))))]
pub struct SaleFacts {
    /// Date the goods were delivered or the service performed.
    pub sale_date: Option<Date>,
    pub supply: Option<Supply>,
    pub service_timing: Option<ServiceVatTiming>,
    /// Date of the debit under the option to account for VAT on debits.
    pub debit_date: Option<Date>,
    pub zero_vat_reason: Option<ZeroVatReason>,
    /// Supporting facts or document references for the reason.
    pub evidence: Option<NonBlank>,
}

/// Whether the source is documented or which fact still needs review. No return field is implied.
#[derive(Debug, Clone, Copy, PartialEq, Eq, sqlx::Type)]
#[sqlx(type_name = "text", rename_all = "snake_case")]
#[cfg_attr(feature = "serde", derive(Serialize), serde(rename_all = "snake_case"))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub enum SaleReview {
    OutsideLiability,
    MissingLiability,
    MissingSaleDate,
    MissingSupply,
    MissingTiming,
    MissingReason,
    MissingEvidence,
    Inconsistent,
    Unsupported,
    Documented,
}

impl SaleFacts {
    fn validate(&self) -> Result<(), Error> {
        if self.service_timing.is_some() && self.supply != Some(Supply::Services) {
            return Err(Error::InvalidValue("VAT timing requires a service".into()));
        }

        if self.debit_date.is_some() && self.service_timing != Some(ServiceVatTiming::Debits) {
            return Err(Error::InvalidValue("a debit date requires VAT on debits".into()));
        }

        Ok(())
    }

    fn review(&self, liability: Option<VatLiability>, vat: SaleVat) -> SaleReview {
        match (liability, self.sale_date) {
            (None, _) => return SaleReview::MissingLiability,
            (_, None) => return SaleReview::MissingSaleDate,
            (Some(VatLiability::Exempt), _) => return SaleReview::OutsideLiability,
            (Some(VatLiability::From(start)), Some(date)) if date < start => return SaleReview::OutsideLiability,
            _ => {}
        }

        if vat == SaleVat::Mixed {
            return SaleReview::Unsupported;
        }

        match (self.zero_vat_reason, self.supply) {
            (None, _) if vat == SaleVat::Zero => SaleReview::MissingReason,
            (Some(_), _) if vat == SaleVat::Charged => SaleReview::Inconsistent,
            (Some(ZeroVatReason::IntraCommunitySupply), Some(Supply::Services))
            | (Some(ZeroVatReason::ServiceOutsideFrance), Some(Supply::Goods)) => SaleReview::Inconsistent,
            _ if vat == SaleVat::Zero && self.evidence.is_none() => SaleReview::MissingEvidence,
            (Some(ZeroVatReason::Other), _) => SaleReview::Unsupported,
            (_, None) => SaleReview::MissingSupply,
            (None, Some(Supply::Services))
                if self.service_timing.is_none()
                    || (self.service_timing == Some(ServiceVatTiming::Debits) && self.debit_date.is_none()) =>
            {
                SaleReview::MissingTiming
            }
            _ => SaleReview::Documented,
        }
    }
}

/// Sale facts assessed against the current source amounts and business dates.
#[derive(Debug)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct Sale {
    pub facts: SaleFacts,
    pub review: SaleReview,
}

impl FromRow<'_, PgRow> for Sale {
    fn from_row(row: &PgRow) -> Result<Self, sqlx::Error> {
        let facts = SaleFacts::from_row(row)?;
        let review = facts.review(VatLiability::from_row(row)?, row.try_get("vat")?);

        Ok(Self { facts, review })
    }
}

impl Identity for Sale {
    type Id = SaleSource;
    const TABLE: &'static str = "sales";
}

impl<C: Connection> ReadOnlyRepository<Sale> for C {
    type Filter = ();

    async fn find(&mut self, (): ()) -> Result<Vec<Record<Sale>>, Error> {
        Ok(sqlx::query_as("SELECT * FROM sales ORDER BY id")
            .fetch_all(self.executor())
            .await?)
    }
}

impl<C: Connection> Handle<'_, C, Sale, AsRepository> {
    /// The invoice sale for a linked payment or the standalone sale. Fails with [Error::NotFound]
    /// when there is no such receipt.
    pub async fn for_receipt(mut self, id: ReceiptId) -> Result<Record<Sale>, Error> {
        sqlx::query_as(
            "SELECT * FROM sales WHERE id = coalesce(
                (SELECT ROW(invoice_id, NULL)::sale_source FROM invoice_payments WHERE receipt_id = $1),
                ROW(NULL, $1)::sale_source)",
        )
        .bind(id)
        .fetch_optional(self.executor())
        .await?
        .ok_or(Error::NotFound)
    }

    /// Records a revision. Fails with [Error::NotFound] for a missing source or a receipt that belongs
    /// to an invoice, or [Error::InvalidValue] for inconsistent service timing.
    pub async fn revise(mut self, id: SaleSource, patch: SaleFactsPatch) -> Result<Record<Sale>, Error> {
        let mut transaction = self.begin_with(IsolationLevel::Serializable).await?;
        let sale = transaction.repository::<Sale>().fetch_by_id(id).await?;
        let mut facts = sale.data.facts;

        facts.apply(patch);
        facts.validate()?;

        sqlx::query(
            "INSERT INTO sale_facts (invoice_id, receipt_id, sale_date, supply, service_timing, debit_date, zero_vat_reason, evidence)
             VALUES ($1,$2,$3,$4,$5,$6,$7,$8)",
        )
        .bind(id.invoice_id)
        .bind(id.receipt_id)
        .bind(facts.sale_date)
        .bind(facts.supply)
        .bind(facts.service_timing)
        .bind(facts.debit_date)
        .bind(facts.zero_vat_reason)
        .bind(facts.evidence)
        .execute(transaction.executor())
        .await?;

        let record = transaction.repository::<Sale>().fetch_by_id(id).await?;

        transaction.commit().await?;

        Ok(record)
    }
}
