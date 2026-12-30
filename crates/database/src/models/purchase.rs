//! Purchases, their corrections and the purchases book.

use acebau_unit::{Exact, Price, WidePrice};
use derive_more::Display;
use sqlx::{
    AssertSqlSafe, FromRow, Postgres,
    postgres::{PgArguments, PgRow},
    query::QueryAs,
};
use time::Date;

use crate::{
    Connection, Error, Executor, Handle, Identity, IsolationLevel, Page, PageQuery, ReadOnlyRepository, Record,
    SqlCompat,
    handle::AsRepository,
    models::{BankMovement, BankMovementFilter, FileId},
    types::{NonBlank, NonNegative, Percentage, Positive},
    views::BookEntry,
};

type PurchasePage = Page<Record<Purchase>>;

/// The identifier of a purchase, unchanged by corrections.
#[derive(Display, Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, sqlx::Type)]
#[sqlx(transparent)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize), serde(transparent))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct PurchaseId(pub i64);

/// Whether the purchase is awaiting review, excluded from deduction or partly or fully retained.
#[derive(Debug, Clone, Copy, PartialEq, Eq, sqlx::Type)]
#[sqlx(type_name = "vat_status", rename_all = "snake_case")]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "snake_case")
)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub enum VatStatus {
    Pending,
    Excluded,
    Retained,
}

/// The CA3 deduction box for equipment (19) or other purchases (20).
#[derive(Debug, Clone, Copy, PartialEq, Eq, sqlx::Type)]
#[sqlx(type_name = "vat_box")]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub enum VatBox {
    #[sqlx(rename = "19")]
    #[cfg_attr(feature = "serde", serde(rename = "19"))]
    Equipment,
    #[sqlx(rename = "20")]
    #[cfg_attr(feature = "serde", serde(rename = "20"))]
    Other,
}

/// The amounts shown on a supplier invoice and their professional use.
#[derive(Debug)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct PurchaseBreakdown {
    pub net: NonNegative<Price>,
    pub vat: NonNegative<Price>,
    pub other_taxes: NonNegative<Price>,
    pub professional_share: Percentage,
}

/// A supplier breakdown or a payment whose VAT is still to be checked against the invoice.
#[derive(Debug)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize), serde(untagged, deny_unknown_fields))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub enum PurchaseEstimate {
    Invoiced(PurchaseBreakdown),
    Paid {
        net: NonNegative<Price>,
        gross: NonNegative<Price>,
        professional_share: Percentage,
    },
}

impl PurchaseEstimate {
    /// Returns the VAT and total without retaining any deduction. Fails with [Error::InvalidValue]
    /// if net exceeds the paid amount or the result cannot be represented exactly.
    pub fn amounts(self) -> Result<PurchaseAmounts, Error> {
        match self {
            Self::Invoiced(breakdown) => breakdown.amounts(),
            Self::Paid {
                net,
                gross,
                professional_share,
            } => PurchaseBreakdown {
                net,
                vat: PurchaseBreakdown::exact(Exact::from(*gross) - Exact::from(*net))?,
                other_taxes: NonNegative::new(Price::default())?,
                professional_share,
            }
            .amounts(),
        }
    }
}

/// Total paid and upper bound on the VAT attributable to the business.
#[derive(Debug)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct PurchaseAmounts {
    pub vat: NonNegative<Price>,
    pub gross: NonNegative<Price>,
    pub professional_vat: NonNegative<Price>,
}

impl PurchaseBreakdown {
    fn gross(&self) -> Exact<Price> {
        Exact::from(*self.net) + Exact::from(*self.vat) + Exact::from(*self.other_taxes)
    }

    fn professional_vat(&self) -> Exact<Price> {
        Exact::from(*self.vat).scaled(self.professional_share.value())
    }

    fn exact(value: Exact<Price>) -> Result<NonNegative<Price>, Error> {
        let price = value
            .clone()
            .carried()
            .map_err(|error| Error::InvalidValue(error.into()))?;
        if Exact::from(price) != value {
            return Err(Error::InvalidValue("amount exceeds decimal precision".into()));
        }
        Ok(NonNegative::new(price)?)
    }

    /// Gives the exact amounts or [Error::InvalidValue] when a result cannot be represented.
    pub fn amounts(&self) -> Result<PurchaseAmounts, Error> {
        Ok(PurchaseAmounts {
            vat: self.vat,
            gross: Self::exact(self.gross())?,
            professional_vat: Self::exact(self.professional_vat())?,
        })
    }
}

/// A payment to a supplier. Gross includes VAT and other taxes.
/// Net and VAT are both absent until the invoice breakdown is known.
#[derive(Debug, Clone, PartialEq, Eq, FromRow)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct PaidPurchase {
    pub supplier: NonBlank,
    pub reference: Option<NonBlank>,
    pub issue_date: Option<Date>,
    pub payment_date: Date,
    /// Absent for a cost shared across activities.
    pub activity: Option<NonBlank>,
    pub category: Option<NonBlank>,
    pub payment_method: NonBlank,
    pub net: Option<NonNegative<Price>>,
    pub vat: Option<NonNegative<Price>>,
    pub other_taxes: NonNegative<Price>,
    pub gross: Positive<Price>,
    /// Fraction used professionally, from 0 to 1.
    pub professional_share: Percentage,
    pub supporting_note: Option<NonBlank>,
    pub vat_status: VatStatus,
    /// Zero unless retained, then at most the professional share of invoiced VAT.
    pub retained_vat: NonNegative<Price>,
    pub vat_box: Option<VatBox>,
    /// First day of the original eligibility month.
    pub original_month: Option<Date>,
    /// Proposed deduction period. Omit both months for automatic allocation.
    pub deduction_month: Option<Date>,
    /// Required only when deduction follows the original month.
    pub catch_up_reason: Option<NonBlank>,
}

impl PaidPurchase {
    pub(super) async fn first_open_month(connection: &mut impl Connection, month: Date) -> Result<Date, Error> {
        Ok(sqlx::query_scalar(
            "SELECT greatest($1::date, (max(period) + interval '1 month')::date)
             FROM monthly_returns WHERE authority = 'tva' AND filing_date IS NOT NULL",
        )
        .bind(month)
        .fetch_one(connection.executor())
        .await?)
    }

    async fn propose_month(&mut self, connection: &mut impl Connection) -> Result<(), Error> {
        if self.vat_status != VatStatus::Retained || self.original_month.is_some() || self.deduction_month.is_some() {
            return Ok(());
        }

        let excluded: bool = sqlx::query_scalar("SELECT purchase_outside_vat($1, $2)")
            .bind(self.payment_date)
            .bind(self.issue_date)
            .fetch_one(connection.executor())
            .await?;

        if excluded {
            self.vat_status = VatStatus::Excluded;
            self.retained_vat = NonNegative::default();
            self.vat_box = None;
            return Ok(());
        }

        let month = self
            .payment_date
            .replace_day(1)
            .map_err(|error| Error::InvalidValue(error.into()))?;
        let deduction = Self::first_open_month(connection, month).await?;

        self.original_month = Some(month);
        self.deduction_month = Some(deduction);
        if deduction > month {
            self.catch_up_reason = Some(NonBlank::new("Purchase completed after filing")?);
        }

        Ok(())
    }

    fn validate(&self) -> Result<(), Error> {
        match (self.net, self.vat) {
            (Some(net), Some(vat)) => {
                let breakdown = PurchaseBreakdown {
                    net,
                    vat,
                    other_taxes: self.other_taxes,
                    professional_share: self.professional_share,
                };
                if breakdown.gross() != Exact::from(*self.gross) {
                    return Err(Error::InvalidValue(
                        "gross must equal net plus VAT and other taxes".into(),
                    ));
                }
                if Exact::from(*self.retained_vat) > breakdown.professional_vat() {
                    return Err(Error::InvalidValue(
                        "retained VAT exceeds the professional share".into(),
                    ));
                }
            }
            (None, None) if self.vat_status == VatStatus::Pending && *self.other_taxes == Price::default() => {}
            _ => return Err(Error::InvalidValue("missing purchase breakdown".into())),
        }

        let retained = self.vat_status == VatStatus::Retained;

        if retained != (*self.retained_vat > Price::from_euros(0))
            || retained != self.vat_box.is_some()
            || retained != self.deduction_month.is_some()
        {
            return Err(Error::InvalidValue("inconsistent VAT review".into()));
        }

        let catch_up = match (self.original_month, self.deduction_month) {
            (None, None) => false,
            (Some(original), None) if original.day() == 1 => false,
            (Some(original), Some(deduction))
                if original.day() == 1 && deduction.day() == 1 && original <= deduction =>
            {
                original < deduction
            }
            _ => return Err(Error::InvalidValue("invalid deduction period".into())),
        };

        if self.catch_up_reason.is_some() != catch_up {
            return Err(Error::InvalidValue("a later deduction needs a catch-up reason".into()));
        }

        Ok(())
    }
}

/// A purchase and its library files, current proof first, followed by earlier versions.
#[derive(Debug, Clone, PartialEq, Eq, FromRow)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct Purchase {
    #[sqlx(flatten)]
    pub payment: PaidPurchase,
    pub evidence_ids: Vec<FileId>,
    /// Return period that actually claimed this purchase, absent when unconfirmed.
    #[cfg_attr(feature = "utoipa", schema(required))]
    pub claimed_month: Option<Date>,
    /// A retained amount outside the current VAT period needs review.
    pub review_status: VatStatus,
    /// VAT retained for the current costs, before a return confirms the deduction.
    pub proposed_vat: NonNegative<Price>,
}

impl Identity for Purchase {
    type Id = PurchaseId;
    const TABLE: &'static str = "purchase_register";
    const ORDER_BY: &'static str = "payment_date DESC, id DESC";
}

/// A full replacement of the purchase's values and the reason for changing them.
#[derive(Debug)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct PurchaseCorrection {
    pub reason: NonBlank,
    pub purchase: PaidPurchase,
}

/// A purchase as recorded on a given date. Only the original has no reason.
#[derive(Debug, FromRow)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct PurchaseEntry {
    pub recorded_on: Date,
    /// The proof current when this entry was superseded, or the current proof for the latest entry.
    pub evidence_id: Option<FileId>,
    pub reason: Option<NonBlank>,
    #[sqlx(flatten)]
    pub purchase: PaidPurchase,
}

/// Limits on the current values of purchases, across all years by default.
#[derive(Debug, Default, Clone)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::IntoParams), into_params(parameter_in = Query))]
pub struct PurchaseFilter {
    /// Only these purchases when present. An empty list selects none.
    #[cfg_attr(feature = "serde", serde(skip))]
    #[cfg_attr(feature = "utoipa", param(ignore))]
    pub ids: Option<Vec<PurchaseId>>,
    /// Earliest payment date, inclusive.
    pub from: Option<Date>,
    /// Latest payment date, inclusive.
    pub to: Option<Date>,
    pub activity: Option<NonBlank>,
    pub payment_method: Option<NonBlank>,
    /// True for shared costs only, false for activity-specific costs only.
    pub shared: Option<bool>,
    /// First day of the deduction month, independent of payment dates.
    pub deduction_month: Option<Date>,
    pub category: Option<NonBlank>,
    /// Literal text in the supplier or reference, ignoring case.
    pub search: Option<NonBlank>,
    /// True for purchases without attached proof, false for those with proof.
    pub missing_evidence: Option<bool>,
    pub vat_status: Option<VatStatus>,
}

impl PurchaseFilter {
    const SELECTION: &'static str = "FROM purchase_register
        WHERE ($1::date IS NULL OR payment_date >= $1)
          AND ($2::date IS NULL OR payment_date <= $2)
          AND ($3::text IS NULL OR activity = $3)
          AND ($4::text IS NULL OR payment_method = $4)
          AND ($5::boolean IS NULL OR (activity IS NULL) = $5)
          AND ($6::date IS NULL OR deduction_month = $6)
          AND ($7::text IS NULL OR category = $7)
          AND ($8::text IS NULL OR strpos(lower(supplier), lower($8)) > 0
              OR strpos(lower(reference), lower($8)) > 0)
          AND ($9::boolean IS NULL OR (cardinality(evidence_ids) = 0) = $9)
          AND ($10::vat_status IS NULL OR review_status = $10)
          AND ($11::bigint[] IS NULL OR id = ANY($11))";

    pub(crate) fn book_entries(&self) -> QueryAs<'_, Postgres, BookEntry<Purchase>, PgArguments> {
        self.records("*, reference AS invoice_reference", None, 0)
    }

    pub(crate) async fn summary(&self, connection: &mut impl Connection) -> Result<(usize, PurchaseTotals), Error> {
        let (count, net, vat, gross, other_taxes, retained_vat) = self
            .query(
                "count(*), CASE WHEN count(net) = count(*) THEN coalesce(sum(net),0)::text END,
                 CASE WHEN count(vat) = count(*) THEN coalesce(sum(vat),0)::text END,
                 coalesce(sum(gross),0)::text, coalesce(sum(other_taxes),0)::text, coalesce(sum(proposed_vat),0)::text",
                "",
            )
            .fetch_one(connection.executor())
            .await?;

        Ok((
            usize::from_sql(count)?,
            PurchaseTotals {
                net,
                vat,
                gross,
                other_taxes,
                retained_vat,
            },
        ))
    }

    fn records<T: for<'r> FromRow<'r, PgRow>>(
        &self,
        columns: &'static str,
        limit: Option<i64>,
        offset: usize,
    ) -> QueryAs<'_, Postgres, T, PgArguments> {
        self.query(
            columns,
            &format!("ORDER BY {} LIMIT $12 OFFSET $13", Purchase::ORDER_BY),
        )
        .bind(limit)
        .bind(offset.to_sql())
    }

    fn query<'a, T>(&'a self, columns: &'static str, order: &str) -> QueryAs<'a, Postgres, T, PgArguments>
    where
        T: for<'r> FromRow<'r, PgRow>,
    {
        sqlx::query_as(AssertSqlSafe(format!("SELECT {columns} {} {order}", Self::SELECTION)))
            .bind(self.from)
            .bind(self.to)
            .bind(&self.activity)
            .bind(&self.payment_method)
            .bind(self.shared)
            .bind(self.deduction_month)
            .bind(&self.category)
            .bind(&self.search)
            .bind(self.missing_evidence)
            .bind(self.vat_status)
            .bind(self.ids.as_deref())
    }
}

/// Exact decimal amounts in euros, zero when empty. An incomplete breakdown
/// leaves the net and VAT totals unknown for the whole selection.
#[derive(Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct PurchaseTotals {
    pub net: Option<NonNegative<WidePrice>>,
    pub vat: Option<NonNegative<WidePrice>>,
    pub gross: NonNegative<WidePrice>,
    pub other_taxes: NonNegative<WidePrice>,
    pub retained_vat: NonNegative<WidePrice>,
}

/// A page of the book, latest payments first, and totals across all its pages.
#[derive(Debug)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct PurchaseBook {
    pub page: PurchasePage,
    pub totals: PurchaseTotals,
}

impl<C: Connection> ReadOnlyRepository<Purchase> for C {
    type Filter = PurchaseFilter;

    async fn find(&mut self, filter: PurchaseFilter) -> Result<Vec<Record<Purchase>>, Error> {
        Ok(filter.records("*", None, 0).fetch_all(self.executor()).await?)
    }
}

impl<C: Connection> Handle<'_, C, Purchase, AsRepository> {
    /// Returns the recorded payment when retrying the same confirmation, even under a
    /// different filename. Fails with [Error::InvalidValue] when a current or earlier
    /// copy of that proof already supports a different payment.
    pub async fn confirmed(
        mut self,
        id: Option<PurchaseId>,
        payment: &PaidPurchase,
        digest: &[u8],
    ) -> Result<Option<Record<Purchase>>, Error> {
        let mut transaction = self.begin_with(IsolationLevel::Serializable).await?;
        let existing: Option<Record<Purchase>> = sqlx::query_as(
            "SELECT p.* FROM purchase_register p JOIN financial_documents d ON d.record_id = p.id
             JOIN files f ON f.id = d.file_id
             WHERE d.purpose = 'purchase_evidence' AND f.content_hash = $1",
        )
        .bind(digest)
        .fetch_optional(transaction.executor())
        .await?;

        if let Some(record) = &existing {
            let mut expected = payment.clone();
            expected.propose_month(&mut transaction).await?;
            if id.is_some_and(|id| id != record.id) || expected != record.payment {
                return Err(Error::InvalidValue("duplicate purchase evidence".into()));
            }
        }

        transaction.commit().await?;
        Ok(existing)
    }

    /// Records a payment once per draft key. Fails with [Error::InvalidValue] for a key
    /// reused with different values, a duplicate invoice, inconsistent amounts or an invalid VAT review.
    pub async fn record(mut self, purchase: &PaidPurchase, key: Option<&NonBlank>) -> Result<Record<Purchase>, Error> {
        self.append(purchase, None, key).await
    }

    /// Completes an existing payment from a supplier document. A different payment date,
    /// gross amount or missing breakdown fails with [Error::InvalidValue].
    pub async fn complete(mut self, id: PurchaseId, purchase: &PaidPurchase) -> Result<Record<Purchase>, Error> {
        let mut transaction = self.begin_with(IsolationLevel::Serializable).await?;
        let current = transaction.repository::<Purchase>().fetch_by_id(id).await?;
        if current.payment.payment_date != purchase.payment_date
            || current.payment.gross != purchase.gross
            || purchase.vat.is_none()
        {
            return Err(Error::InvalidValue("the invoice must match the payment".into()));
        }
        let correction = PurchaseCorrection {
            reason: NonBlank::new("Purchase evidence received")?,
            purchase: purchase.clone(),
        };
        let record = transaction.repository::<Purchase>().correct(id, &correction).await?;
        transaction.commit().await?;
        Ok(record)
    }

    /// Preserves the previous values and evidence. Has the same limits as recording a payment.
    /// Fails with [Error::NotFound] for an unknown purchase or [Error::InvalidValue] when the
    /// corrected total conflicts with a bank movement.
    pub async fn correct(mut self, id: PurchaseId, correction: &PurchaseCorrection) -> Result<Record<Purchase>, Error> {
        self.append(&correction.purchase, Some((id, &correction.reason)), None)
            .await
    }

    async fn append(
        &mut self,
        purchase: &PaidPurchase,
        correction: Option<(PurchaseId, &NonBlank)>,
        key: Option<&NonBlank>,
    ) -> Result<Record<Purchase>, Error> {
        let (original, reason) = correction.unzip();

        let isolation = if original.is_some() {
            IsolationLevel::Serializable
        } else {
            IsolationLevel::RepeatableRead
        };

        let mut transaction = self.begin_with(isolation).await?;
        let mut purchase = purchase.clone();
        purchase.propose_month(&mut transaction).await?;
        purchase.validate()?;

        if let Some(key) = key {
            let previous: Option<Record<Purchase>> = sqlx::query_as(
                "SELECT * FROM purchase_register WHERE id = (SELECT id FROM purchase_entries WHERE creation_key = $1)",
            )
            .bind(key)
            .fetch_optional(transaction.executor())
            .await?;
            if let Some(record) = previous {
                if record.payment != purchase {
                    return Err(Error::InvalidValue(
                        "purchase draft already recorded with different values".into(),
                    ));
                }
                transaction.commit().await?;
                return Ok(record);
            }
        }

        if let Some(id) = original {
            let filter = BankMovementFilter {
                purchase_id: Some(id),
                ..Default::default()
            };

            for movement in transaction.repository::<BankMovement>().find(filter).await? {
                movement.check_amount(-purchase.gross.value())?;
            }

            Purchase::supersede(&mut transaction, id).await?;
        }

        let id = sqlx::query_scalar(
            "INSERT INTO purchase_entries
            (original_id,reason,supplier,reference,issue_date,payment_date,activity,category,payment_method,
             net,vat,other_taxes,gross,professional_share,supporting_note,vat_status,retained_vat,vat_box,
             original_month,deduction_month,catch_up_reason,creation_key)
            VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17,$18,$19,$20,$21,$22)
            ON CONFLICT DO NOTHING RETURNING id",
        )
        .bind(original)
        .bind(reason)
        .bind(&purchase.supplier)
        .bind(&purchase.reference)
        .bind(purchase.issue_date)
        .bind(purchase.payment_date)
        .bind(&purchase.activity)
        .bind(&purchase.category)
        .bind(&purchase.payment_method)
        .bind(purchase.net)
        .bind(purchase.vat)
        .bind(purchase.other_taxes)
        .bind(purchase.gross)
        .bind(purchase.professional_share)
        .bind(&purchase.supporting_note)
        .bind(purchase.vat_status)
        .bind(purchase.retained_vat)
        .bind(purchase.vat_box)
        .bind(purchase.original_month)
        .bind(purchase.deduction_month)
        .bind(&purchase.catch_up_reason)
        .bind(key)
        .fetch_optional(transaction.executor())
        .await?
        .ok_or_else(|| Error::InvalidValue("duplicate supplier invoice".into()))?;

        let record = transaction.repository::<Purchase>().fetch_by_id(id).await?;

        transaction.commit().await?;

        Ok(record)
    }

    /// Retires a purchase and releases its bank match. Filed lines and original
    /// documents remain intact. Fails with [Error::NotFound] for an unknown purchase.
    pub async fn retire(mut self, id: PurchaseId) -> Result<(), Error> {
        let mut transaction = self.begin_with(IsolationLevel::Serializable).await?;
        Purchase::supersede(&mut transaction, id).await?;
        sqlx::query("UPDATE bank_movements SET purchase_id = NULL WHERE purchase_id = $1")
            .bind(id)
            .execute(transaction.executor())
            .await?;
        transaction.commit().await
    }

    /// The original followed by every correction in recording order. Fails with [Error::NotFound]
    /// for an unknown purchase.
    pub async fn history(mut self, id: PurchaseId) -> Result<Vec<PurchaseEntry>, Error> {
        let entries = sqlx::query_as(
            "SELECT e.*, CASE WHEN e.superseded THEN e.previous_evidence_id ELSE p.evidence_ids[1] END AS evidence_id
             FROM purchase_entries e JOIN purchases p USING (id) WHERE e.id = $1 ORDER BY e.entry_id",
        )
        .bind(id)
        .fetch_all(self.executor())
        .await?;

        if entries.is_empty() {
            return Err(Error::NotFound);
        }

        Ok(entries)
    }

    /// Reads the selected page and totals together. Fails with [Error::IsolationLevel] inside a
    /// transaction weaker than repeatable read.
    pub async fn book(mut self, filter: PurchaseFilter, page: PageQuery) -> Result<PurchaseBook, Error> {
        let (limit, offset) = match page {
            PageQuery::All => (None, 0),
            PageQuery::Page { limit, offset } => (Some(limit.get().to_sql()), offset),
        };

        let mut transaction = self.begin_with(IsolationLevel::RepeatableRead).await?;
        let (count, totals) = filter.summary(&mut transaction).await?;

        let records = filter
            .records("*", limit, offset)
            .fetch_all(transaction.executor())
            .await?;

        transaction.commit().await?;

        Ok(PurchaseBook {
            page: Page::new(records, offset, count),
            totals,
        })
    }
}

impl Purchase {
    async fn supersede(connection: &mut impl Connection, id: PurchaseId) -> Result<(), Error> {
        sqlx::query(
            "UPDATE purchase_entries SET superseded = true,
                previous_evidence_id = (SELECT evidence_ids[1] FROM purchases WHERE id = $1)
             WHERE id = $1 AND NOT superseded RETURNING id",
        )
        .bind(id)
        .fetch_optional(connection.executor())
        .await?
        .ok_or(Error::NotFound)?;
        Ok(())
    }
}
