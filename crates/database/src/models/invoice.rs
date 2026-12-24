//! Issued invoices, their collections and credit notes.

use acebau_unit::{Exact, Price, ReportedPrice};
use sqlx::FromRow;
use time::Date;

use crate::{
    Connection, Error, Executor, Handle, Identity, IsolationLevel, ReadOnlyRepository, Record,
    handle::AsRepository,
    models::{DocumentPurpose, File, FileId, FinancialDocument, Receipt, ReceiptId},
    types::{NonBlank, NonNegative, Positive},
};

/// The identifier of an issued invoice.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, sqlx::Type)]
#[sqlx(transparent)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize), serde(transparent))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct InvoiceId(pub i64);

/// The description and amounts of one line as issued.
#[derive(Debug, sqlx::Type)]
#[sqlx(type_name = "invoice_line")]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct InvoiceLine {
    pub description: NonBlank,
    pub net: NonNegative<Price>,
    pub vat: NonNegative<Price>,
}

/// An external invoice. Its lines must add up to its totals.
#[derive(Debug, FromRow)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct IssuedInvoice {
    pub source: NonBlank,
    pub reference: NonBlank,
    pub customer: NonBlank,
    pub activity: NonBlank,
    pub issue_date: Date,
    pub due_date: Date,
    pub lines: Vec<InvoiceLine>,
    pub net: NonNegative<Price>,
    pub vat: NonNegative<Price>,
    pub gross: Positive<Price>,
}

impl IssuedInvoice {
    fn validate(&self) -> Result<(), Error> {
        if self.due_date < self.issue_date {
            return Err(Error::InvalidValue("due date precedes issue".into()));
        }

        let (net, vat) = self.lines.iter().fold(
            (Exact::from(Price::from_euros(0)), Exact::from(Price::from_euros(0))),
            |(net, vat), line| (net + Exact::from(*line.net), vat + Exact::from(*line.vat)),
        );

        if net != Exact::from(*self.net) || vat != Exact::from(*self.vat) || net + vat != Exact::from(*self.gross) {
            return Err(Error::InvalidValue("invoice lines and totals disagree".into()));
        }

        Ok(())
    }
}

/// A reduction of an invoice, in positive amounts.
#[derive(Debug, sqlx::Type)]
#[sqlx(type_name = "credit_note")]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct CreditNote {
    pub reference: NonBlank,
    pub issue_date: Date,
    pub net: NonNegative<Price>,
    pub vat: NonNegative<Price>,
    pub gross: Positive<Price>,
}

/// A new collection with a stable key for retries, or a whole receipt already in the book.
#[derive(Debug)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Deserialize),
    serde(rename_all = "snake_case", deny_unknown_fields)
)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub enum InvoicePayment {
    New { key: NonBlank, receipt: Box<Receipt> },
    Existing { receipt_id: ReceiptId },
}

/// A linked receipt's identity and current collection date.
#[derive(Debug, sqlx::Type)]
#[sqlx(type_name = "invoice_receipt")]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct InvoiceReceipt {
    pub receipt_id: ReceiptId,
    pub collection_date: Date,
}

/// An invoice with its supporting files, payments and exact unpaid amount in euros including VAT.
#[derive(Debug, FromRow)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct Invoice {
    #[sqlx(flatten)]
    pub issued: IssuedInvoice,
    /// Library files, current original first, followed by earlier versions.
    pub original_ids: Vec<FileId>,
    pub receipt_ids: Vec<ReceiptId>,
    /// Linked receipts in collection date and receipt ID order. Empty when there are no linked receipts.
    pub receipts: Vec<InvoiceReceipt>,
    pub credit_notes: Vec<CreditNote>,
    pub outstanding: ReportedPrice,
    pub overdue: bool,
    #[cfg_attr(feature = "serde", serde(skip))]
    valid: bool,
}

impl Identity for Invoice {
    type Id = InvoiceId;
    const TABLE: &'static str = "invoices";
    const ORDER_BY: &'static str = "due_date, id";
}

impl<C: Connection> ReadOnlyRepository<Invoice> for C {
    type Filter = ();

    async fn find(&mut self, (): ()) -> Result<Vec<Record<Invoice>>, Error> {
        Ok(sqlx::query_as("SELECT * FROM invoices ORDER BY due_date, id")
            .fetch_all(self.executor())
            .await?)
    }
}

impl<C: Connection> Handle<'_, C, Invoice, AsRepository> {
    /// Records an issued invoice. Fails with [Error::InvalidValue] for a duplicate reference at its source,
    /// inconsistent totals or a due date before issue.
    pub async fn register(mut self, issued: &IssuedInvoice) -> Result<Record<Invoice>, Error> {
        let mut transaction = self.begin().await?;
        let id = transaction.repository::<Invoice>().insert_issued(issued).await?;
        let record = transaction.repository::<Invoice>().fetch_by_id(id).await?;

        transaction.commit().await?;

        Ok(record)
    }

    /// Records a reviewed invoice with its original, without recording a collection.
    /// Fails with [Error::InvalidValue] for an invalid invoice or document, a duplicate source and
    /// reference, content already retained as a sales invoice (including earlier versions), or when
    /// the latest originals cannot be checked for duplicates.
    pub async fn confirm(
        mut self,
        issued: &IssuedInvoice,
        file: File,
        header: &[u8],
    ) -> Result<Record<Invoice>, Error> {
        let hash = file
            .content_hash
            .as_deref()
            .ok_or_else(|| Error::InvalidValue("missing invoice digest".into()))?;

        let mut transaction = self.begin().await?;

        if transaction.isolation_level() != IsolationLevel::ReadCommitted {
            return Err(Error::InvalidValue(
                "invoice confirmation requires read committed".into(),
            ));
        }

        // Wait for a concurrent confirmation of these bytes before reading the committed history.
        sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended(encode($1, 'hex'), 0))")
            .bind(hash)
            .execute(transaction.executor())
            .await?;

        let duplicate: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT FROM financial_documents JOIN files ON files.id = file_id
             WHERE purpose = 'sales_invoice' AND content_hash = $1)",
        )
        .bind(hash)
        .fetch_one(transaction.executor())
        .await?;

        if duplicate {
            return Err(Error::InvalidValue("duplicate invoice original".into()));
        }

        let id = transaction.repository::<Invoice>().insert_issued(issued).await?;
        let document = FinancialDocument {
            purpose: DocumentPurpose::SalesInvoice,
            record_id: id.0,
        };

        transaction
            .repository::<File>()
            .insert_document(document, file, header)
            .await?;

        let record = transaction.repository::<Invoice>().fetch_by_id(id).await?;

        transaction.commit().await?;

        Ok(record)
    }

    async fn insert_issued(mut self, issued: &IssuedInvoice) -> Result<InvoiceId, Error> {
        issued.validate()?;

        sqlx::query_scalar(
            "INSERT INTO issued_invoices
            (source, reference, customer, activity, issue_date, due_date, lines, net, vat, gross)
            VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10) ON CONFLICT DO NOTHING RETURNING id",
        )
        .bind(&issued.source)
        .bind(&issued.reference)
        .bind(&issued.customer)
        .bind(&issued.activity)
        .bind(issued.issue_date)
        .bind(issued.due_date)
        .bind(&issued.lines)
        .bind(issued.net)
        .bind(issued.vat)
        .bind(issued.gross)
        .fetch_optional(self.executor())
        .await?
        .ok_or_else(|| Error::InvalidValue("duplicate invoice".into()))
    }

    pub(super) async fn checked(self, id: InvoiceId) -> Result<Record<Invoice>, Error> {
        let invoice = self.fetch_by_id(id).await?;

        if !invoice.valid {
            return Err(Error::InvalidValue(
                "collection or credit conflicts with invoice".into(),
            ));
        }

        Ok(invoice)
    }

    /// Credits an invoice. Fails with [Error::NotFound] for an unknown invoice or [Error::InvalidValue]
    /// for a duplicate reference, an earlier issue date or inconsistent amounts.
    pub async fn credit(mut self, id: InvoiceId, note: &CreditNote) -> Result<Record<Invoice>, Error> {
        let mut transaction = self.begin_with(IsolationLevel::Serializable).await?;
        let invoice = transaction.repository::<Invoice>().fetch_by_id(id).await?;

        if note.issue_date < invoice.issued.issue_date
            || Exact::from(*note.net) + Exact::from(*note.vat) != Exact::from(*note.gross)
        {
            return Err(Error::InvalidValue("inconsistent credit note".into()));
        }

        sqlx::query_scalar::<_, InvoiceId>(
            "INSERT INTO credit_notes (invoice_id, reference, issue_date, net, vat, gross)
            VALUES ($1,$2,$3,$4,$5,$6) ON CONFLICT DO NOTHING RETURNING invoice_id",
        )
        .bind(id)
        .bind(&note.reference)
        .bind(note.issue_date)
        .bind(note.net)
        .bind(note.vat)
        .bind(note.gross)
        .fetch_optional(transaction.executor())
        .await?
        .ok_or_else(|| Error::InvalidValue("duplicate credit note".into()))?;

        let record = transaction.repository::<Invoice>().checked(id).await?;

        transaction.commit().await?;

        Ok(record)
    }

    /// Unallocated collections compatible with the invoice and its remaining net and VAT, newest first.
    /// Fails with [Error::NotFound] for an unknown invoice.
    pub async fn eligible_receipts(mut self, id: InvoiceId) -> Result<Vec<Record<Receipt>>, Error> {
        let mut transaction = self.begin_with(IsolationLevel::RepeatableRead).await?;

        transaction.repository::<Invoice>().ensure_exists(id).await?;

        let receipts = sqlx::query_as(
            "SELECT * FROM eligible_invoice_receipts WHERE invoice_id = $1 ORDER BY collection_date DESC, id DESC",
        )
        .bind(id)
        .fetch_all(transaction.executor())
        .await?;

        transaction.commit().await?;

        Ok(receipts)
    }

    /// Applies a receipt once. A new receipt inherits the invoice reference and issue date when omitted.
    /// Fails with [Error::NotFound] for an unknown invoice or receipt, or
    /// [Error::InvalidValue] if the key was reused for another payment or the receipt conflicts with the invoice.
    pub async fn pay(mut self, id: InvoiceId, payment: InvoicePayment) -> Result<Record<Invoice>, Error> {
        let mut transaction = self.begin_with(IsolationLevel::Serializable).await?;
        let invoice = transaction.repository::<Invoice>().fetch_by_id(id).await?;

        let (receipt_id, key) = match payment {
            InvoicePayment::Existing { receipt_id } => {
                if invoice.receipt_ids.contains(&receipt_id) {
                    return Ok(invoice);
                }

                transaction.repository::<Receipt>().ensure_exists(receipt_id).await?;

                (receipt_id, None)
            }
            InvoicePayment::New { key, mut receipt } => {
                receipt
                    .reference
                    .get_or_insert_with(|| invoice.issued.reference.clone());
                receipt.issue_date.get_or_insert(invoice.issued.issue_date);

                let previous = sqlx::query_as::<_, Record<Receipt>>(
                    "SELECT r.* FROM invoice_payments p
                    JOIN receipt_entries r ON r.initial_id = p.receipt_id WHERE payment_key = $1",
                )
                .bind(&key)
                .fetch_optional(transaction.executor())
                .await?;

                if let Some(previous) = previous {
                    if invoice.receipt_ids.contains(&previous.id) && previous.data == *receipt {
                        return Ok(invoice);
                    }

                    return Err(Error::InvalidValue("payment key already used".into()));
                }

                let record = transaction.repository::<Receipt>().collect(&receipt).await?;

                (record.id, Some(key))
            }
        };

        sqlx::query_scalar::<_, ReceiptId>(
            "INSERT INTO invoice_payments (invoice_id, receipt_id, payment_key)
            SELECT invoice_id, id, $3 FROM eligible_invoice_receipts WHERE invoice_id = $1 AND id = $2
            ON CONFLICT DO NOTHING RETURNING receipt_id",
        )
        .bind(id)
        .bind(receipt_id)
        .bind(key)
        .fetch_optional(transaction.executor())
        .await?
        .ok_or_else(|| Error::InvalidValue("payment already allocated or incompatible with invoice".into()))?;

        let record = transaction.repository::<Invoice>().fetch_by_id(id).await?;

        transaction.commit().await?;

        Ok(record)
    }
}
