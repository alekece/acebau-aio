//! Collections, their corrections and the receipts book.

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
    models::{BankMovement, BankMovementFilter, Invoice},
    types::{NonBlank, NonNegative, Positive},
    views::{BookEntry, accounting::RecentReceipt},
};

type ReceiptPage = Page<Record<Receipt>>;

/// The identifier of a collection, unchanged by corrections.
#[derive(Display, Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, sqlx::Type)]
#[sqlx(transparent)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize), serde(transparent))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct ReceiptId(pub i64);

/// Money received from a customer. The gross amount must equal net plus VAT.
#[derive(Debug, Clone, PartialEq, Eq, FromRow)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct Receipt {
    pub collection_date: Date,
    pub issue_date: Option<Date>,
    pub vat_date: Option<Date>,
    pub customer: NonBlank,
    pub reference: Option<NonBlank>,
    pub origin: NonBlank,
    pub nature: NonBlank,
    pub activity: NonBlank,
    pub payment_method: NonBlank,
    pub net: NonNegative<Price>,
    pub vat: NonNegative<Price>,
    pub gross: Positive<Price>,
}

impl Identity for Receipt {
    type Id = ReceiptId;
    const TABLE: &'static str = "receipts";
    const ORDER_BY: &'static str = "collection_date DESC, id DESC";
}

/// A full replacement of the collection's values and the reason for changing them.
#[derive(Debug)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct ReceiptCorrection {
    pub reason: NonBlank,
    pub receipt: Receipt,
}

/// A collection as recorded on a given date. Only the original has no reason.
#[derive(Debug, FromRow)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct ReceiptEntry {
    pub recorded_on: Date,
    pub reason: Option<NonBlank>,
    #[sqlx(flatten)]
    pub receipt: Receipt,
}

/// Limits on the current values of collections, across all years by default.
#[derive(Debug, Default, Clone)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::IntoParams), into_params(parameter_in = Query))]
pub struct ReceiptFilter {
    /// Earliest collection date, inclusive.
    pub from: Option<Date>,
    /// Latest collection date, inclusive.
    pub to: Option<Date>,
    /// Comma-separated calendar months (1–12), within the date limits.
    #[cfg_attr(feature = "serde", serde(default, deserialize_with = "ReceiptFilter::months"))]
    #[cfg_attr(feature = "utoipa", param(value_type = Option<String>))]
    pub months: Option<Vec<i16>>,
    pub activity: Option<NonBlank>,
    pub payment_method: Option<NonBlank>,
    pub origin: Option<NonBlank>,
    pub nature: Option<NonBlank>,
    /// Literal text in the customer, reference, origin or nature, ignoring case.
    pub search: Option<NonBlank>,
}

impl ReceiptFilter {
    #[cfg(feature = "serde")]
    fn months<'de, D: serde::Deserializer<'de>>(input: D) -> Result<Option<Vec<i16>>, D::Error> {
        let raw = <String as serde::Deserialize>::deserialize(input)?;
        raw.split(',')
            .map(|s| {
                s.parse()
                    .ok()
                    .filter(|n| (1..=12).contains(n))
                    .ok_or_else(|| serde::de::Error::custom("expected a month number between 1 and 12"))
            })
            .collect::<Result<Vec<_>, _>>()
            .map(Some)
    }

    const SELECTION: &'static str = "FROM receipts
        LEFT JOIN (
            SELECT p.receipt_id, p.invoice_id, i.reference AS linked_reference, i.issue_date AS linked_issue_date
            FROM invoice_payments p JOIN issued_invoices i ON i.id = p.invoice_id
        ) linked ON linked.receipt_id = receipts.id
        WHERE ($1::date IS NULL OR collection_date >= $1)
          AND ($2::date IS NULL OR collection_date <= $2)
          AND ($8::smallint[] IS NULL OR extract(month FROM collection_date)::smallint = ANY($8))
          AND ($3::text IS NULL OR activity = $3)
          AND ($4::text IS NULL OR payment_method = $4)
          AND ($5::text IS NULL OR origin = $5)
          AND ($6::text IS NULL OR nature = $6)
          AND ($7::text IS NULL OR strpos(lower(customer), lower($7)) > 0
              OR strpos(lower(coalesce(reference, linked_reference)), lower($7)) > 0
              OR strpos(lower(origin), lower($7)) > 0
              OR strpos(lower(nature), lower($7)) > 0)";

    pub(crate) fn recent(&self) -> QueryAs<'_, Postgres, RecentReceipt, PgArguments> {
        self.records(
            "id, invoice_id, collection_date, coalesce(issue_date, linked_issue_date) AS issue_date,
             vat_date, customer, coalesce(reference, linked_reference) AS reference, origin, nature,
             activity, payment_method, net, vat, gross",
            Some(5),
            0,
        )
    }

    pub(crate) fn book_entries(&self, limit: Option<i64>) -> QueryAs<'_, Postgres, BookEntry<Receipt>, PgArguments> {
        self.records(
            "id, entry_id, recorded_on, reason, collection_date, coalesce(issue_date, linked_issue_date) AS issue_date,
                 vat_date, customer, reference, origin, nature, activity, payment_method, net, vat, gross,
                 coalesce(reference, linked_reference) AS invoice_reference",
            limit,
            0,
        )
    }

    pub(crate) async fn summary(&self, connection: &mut impl Connection) -> Result<(usize, ReceiptTotals), Error> {
        let (count, net, vat, gross) = self
            .query(
                "count(*), coalesce(sum(net),0)::text, coalesce(sum(vat),0)::text,
                 coalesce(sum(gross),0)::text",
                "",
            )
            .fetch_one(connection.executor())
            .await?;

        Ok((usize::from_sql(count)?, ReceiptTotals { net, vat, gross }))
    }

    fn records<T: for<'r> FromRow<'r, PgRow>>(
        &self,
        columns: &'static str,
        limit: Option<i64>,
        offset: usize,
    ) -> QueryAs<'_, Postgres, T, PgArguments> {
        self.query(columns, &format!("ORDER BY {} LIMIT $9 OFFSET $10", Receipt::ORDER_BY))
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
            .bind(&self.origin)
            .bind(&self.nature)
            .bind(&self.search)
            .bind(&self.months)
    }
}

/// Exact decimal amounts in euros across the whole selection, zero when empty.
#[derive(Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct ReceiptTotals {
    pub net: NonNegative<WidePrice>,
    pub vat: NonNegative<WidePrice>,
    pub gross: NonNegative<WidePrice>,
}

/// A page of the book, newest collections first, and totals across all its pages.
#[derive(Debug)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct ReceiptBook {
    pub page: ReceiptPage,
    pub totals: ReceiptTotals,
}

impl<C: Connection> ReadOnlyRepository<Receipt> for C {
    type Filter = ReceiptFilter;

    async fn find(&mut self, filter: ReceiptFilter) -> Result<Vec<Record<Receipt>>, Error> {
        Ok(filter.records("*", None, 0).fetch_all(self.executor()).await?)
    }
}

impl<C: Connection> Handle<'_, C, Receipt, AsRepository> {
    /// Records a collection. Fails with [Error::InvalidValue] when the amounts do not balance.
    pub async fn collect(mut self, receipt: &Receipt) -> Result<Record<Receipt>, Error> {
        self.append(receipt, None).await
    }

    /// Preserves the old values and records the corrected collection. Fails with [Error::NotFound]
    /// for an unknown collection or [Error::InvalidValue] when the amounts do not balance or conflict
    /// with its invoice or bank movement.
    pub async fn correct(mut self, id: ReceiptId, correction: &ReceiptCorrection) -> Result<Record<Receipt>, Error> {
        let mut transaction = self.begin_with(IsolationLevel::Serializable).await?;

        let record = transaction
            .repository::<Receipt>()
            .append(&correction.receipt, Some((id, &correction.reason)))
            .await?;

        let filter = BankMovementFilter {
            receipt_id: Some(id),
            ..Default::default()
        };

        for movement in transaction.repository::<BankMovement>().find(filter).await? {
            movement.check_amount(record.gross.value())?;
        }

        let invoice_id = sqlx::query_scalar("SELECT invoice_id FROM invoice_payments WHERE receipt_id = $1")
            .bind(id)
            .fetch_optional(transaction.executor())
            .await?;

        if let Some(invoice_id) = invoice_id {
            transaction.repository::<Invoice>().checked(invoice_id).await?;
        }

        transaction.commit().await?;

        Ok(record)
    }

    pub(super) async fn append(
        &mut self,
        receipt: &Receipt,
        correction: Option<(ReceiptId, &NonBlank)>,
    ) -> Result<Record<Receipt>, Error> {
        if Exact::from(*receipt.net) + Exact::from(*receipt.vat) != Exact::from(*receipt.gross) {
            return Err(Error::InvalidValue("gross must equal net plus VAT".into()));
        }

        let (original, reason) = correction.unzip();

        let record = sqlx::query_as(
            "INSERT INTO receipt_entries
            (original_id, reason, collection_date, issue_date, vat_date, customer, reference, origin, nature,
             activity, payment_method, net, vat, gross)
            SELECT $1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14
            WHERE $1::bigint IS NULL OR EXISTS (SELECT FROM receipts WHERE id = $1)
            RETURNING *",
        )
        .bind(original)
        .bind(reason)
        .bind(receipt.collection_date)
        .bind(receipt.issue_date)
        .bind(receipt.vat_date)
        .bind(&receipt.customer)
        .bind(&receipt.reference)
        .bind(&receipt.origin)
        .bind(&receipt.nature)
        .bind(&receipt.activity)
        .bind(&receipt.payment_method)
        .bind(receipt.net)
        .bind(receipt.vat)
        .bind(receipt.gross)
        .fetch_optional(self.executor())
        .await?;

        record.ok_or(Error::NotFound)
    }

    /// The original followed by every correction in recording order. Fails with [Error::NotFound]
    /// for an unknown collection.
    pub async fn history(mut self, id: ReceiptId) -> Result<Vec<ReceiptEntry>, Error> {
        let entries = sqlx::query_as("SELECT * FROM receipt_entries WHERE id = $1 ORDER BY entry_id")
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
    pub async fn book(mut self, filter: ReceiptFilter, page: PageQuery) -> Result<ReceiptBook, Error> {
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

        Ok(ReceiptBook {
            page: Page::new(records, offset, count),
            totals,
        })
    }
}
