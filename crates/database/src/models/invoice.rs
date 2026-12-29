//! Issued invoices, their collections and credit notes.

use acebau_unit::{Exact, Price, WidePrice};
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

/// An external invoice. When itemised, its lines add up to its totals.
#[derive(Debug, FromRow)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct IssuedInvoice {
    /// The original issuer or import format, independent of the chosen sales channel.
    pub source: NonBlank,
    #[cfg_attr(feature = "serde", serde(skip_serializing_if = "Option::is_none"))]
    pub sales_channel: Option<NonBlank>,
    pub reference: NonBlank,
    pub customer: NonBlank,
    pub activity: NonBlank,
    pub issue_date: Date,
    pub due_date: Option<Date>,
    pub lines: Vec<InvoiceLine>,
    pub net: NonNegative<Price>,
    pub vat: NonNegative<Price>,
    pub gross: Positive<Price>,
}

/// Amounts entered before committing a sales invoice.
#[derive(Debug)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct InvoiceAmountsInput {
    pub net: NonNegative<Price>,
    pub vat: NonNegative<Price>,
    pub lines: Vec<InvoiceLine>,
}

/// Exact amount due and agreement with the optional itemisation.
#[derive(Debug)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct InvoiceAmounts {
    pub gross: Positive<Price>,
    pub lines_agree: bool,
}

impl InvoiceAmountsInput {
    /// Gives the gross amount or [Error::InvalidValue] when it is zero or out of range.
    pub fn amounts(&self) -> Result<InvoiceAmounts, Error> {
        InvoiceAmounts::compute(*self.net, *self.vat, &self.lines)
    }
}

impl InvoiceAmounts {
    fn compute(net: Price, vat: Price, lines: &[InvoiceLine]) -> Result<Self, Error> {
        let total = Exact::from(net) + Exact::from(vat);
        let gross = total
            .clone()
            .carried()
            .map_err(|error| Error::InvalidValue(error.into()))?;
        if Exact::from(gross) != total {
            return Err(Error::InvalidValue("invoice amount exceeds decimal precision".into()));
        }
        let (subtotal, tax) = lines.iter().fold(
            (Exact::from(Price::from_euros(0)), Exact::from(Price::from_euros(0))),
            |(net, vat), line| (net + Exact::from(*line.net), vat + Exact::from(*line.vat)),
        );

        Ok(Self {
            gross: Positive::new(gross)?,
            lines_agree: lines.is_empty() || (subtotal == Exact::from(net) && tax == Exact::from(vat)),
        })
    }
}

impl IssuedInvoice {
    fn validate(&self) -> Result<(), Error> {
        if self.due_date.is_some_and(|date| date < self.issue_date) {
            return Err(Error::InvalidValue("due date precedes issue".into()));
        }
        let amounts = InvoiceAmounts::compute(*self.net, *self.vat, &self.lines)?;
        if *amounts.gross != *self.gross {
            return Err(Error::InvalidValue("gross must equal net plus VAT".into()));
        }
        if !amounts.lines_agree {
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

/// Full payment made at the time an invoice is entered.
#[derive(Debug)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize), serde(deny_unknown_fields))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct InvoiceCollection {
    pub collection_date: Date,
    pub payment_method: NonBlank,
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
    Balance {
        key: NonBlank,
        collection_date: Date,
        payment_method: NonBlank,
        gross: Positive<Price>,
    },
    New {
        key: NonBlank,
        receipt: Box<Receipt>,
    },
    Existing {
        receipt_id: ReceiptId,
    },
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
    /// Sum actually received, excluding credits.
    pub collected: WidePrice,
    pub outstanding: WidePrice,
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
    pub async fn register(
        mut self,
        issued: &IssuedInvoice,
        collection: Option<InvoiceCollection>,
    ) -> Result<Record<Invoice>, Error> {
        let mut transaction = self.begin().await?;
        let id = transaction
            .repository::<Invoice>()
            .insert_issued(issued, collection)
            .await?;
        let record = transaction.repository::<Invoice>().fetch_by_id(id).await?;

        transaction.commit().await?;

        Ok(record)
    }

    /// Records a reviewed invoice with its original and optional first payment.
    /// Fails with [Error::InvalidValue] for an invalid invoice or document, a duplicate source and
    /// reference, content already retained as a sales invoice (including earlier versions), or when
    /// the latest originals cannot be checked for duplicates.
    pub async fn confirm(
        mut self,
        issued: &IssuedInvoice,
        collection: Option<InvoiceCollection>,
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
             JOIN issued_invoices i ON i.id = record_id AND i.cancelled_on IS NULL
             WHERE purpose = 'sales_invoice' AND content_hash = $1)",
        )
        .bind(hash)
        .fetch_one(transaction.executor())
        .await?;

        if duplicate {
            return Err(Error::InvalidValue("duplicate invoice original".into()));
        }

        let id = transaction
            .repository::<Invoice>()
            .insert_issued(issued, collection)
            .await?;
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

    async fn insert_issued(
        mut self,
        issued: &IssuedInvoice,
        collection: Option<InvoiceCollection>,
    ) -> Result<InvoiceId, Error> {
        issued.validate()?;

        let id = sqlx::query_scalar(
            "INSERT INTO issued_invoices
            (source, reference, customer, activity, issue_date, due_date, lines, net, vat, gross, sales_channel)
            VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11) ON CONFLICT DO NOTHING RETURNING id",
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
        .bind(&issued.sales_channel)
        .fetch_optional(self.executor())
        .await?
        .ok_or_else(|| Error::InvalidValue("duplicate invoice".into()))?;

        if let Some(payment) = collection {
            self.collect_balance(id, payment, issued.gross, None).await?;
        }

        Ok(id)
    }

    pub(super) async fn collect_balance(
        mut self,
        id: InvoiceId,
        payment: InvoiceCollection,
        gross: Positive<Price>,
        key: Option<NonBlank>,
    ) -> Result<ReceiptId, Error> {
        let receipt = sqlx::query_as::<_, Receipt>(
            "SELECT $2::date AS collection_date, issue_date, NULL::date AS vat_date,
                    customer, reference, coalesce(sales_channel, source) AS origin,
                    activity AS nature, activity, $3::text AS payment_method,
                    remaining_net AS net, remaining_vat AS vat, remaining_net + remaining_vat AS gross
             FROM invoices WHERE id = $1 AND remaining_net + remaining_vat = $4 AND valid",
        )
        .bind(id)
        .bind(payment.collection_date)
        .bind(payment.payment_method)
        .bind(gross)
        .fetch_optional(self.executor())
        .await?
        .ok_or_else(|| Error::InvalidValue("invoice balance changed".into()))?;

        let collected = self.repository::<Receipt>().collect(&receipt).await?;

        sqlx::query("INSERT INTO invoice_payments (invoice_id, receipt_id, payment_key) VALUES ($1, $2, $3)")
            .bind(id)
            .bind(collected.id)
            .bind(key)
            .execute(self.executor())
            .await?;

        Ok(collected.id)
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

    /// Corrects the transcription and its references in the book, leaving original files,
    /// payment amounts and earlier versions of the receipts intact.
    /// Fails with [Error::NotFound] for an unknown invoice or [Error::InvalidValue] when the
    /// correction changes the source, duplicates an invoice or conflicts with payments or credits.
    pub async fn revise(mut self, id: InvoiceId, issued: &IssuedInvoice) -> Result<Record<Invoice>, Error> {
        issued.validate()?;
        let mut transaction = self.begin_with(IsolationLevel::Serializable).await?;
        let current = transaction.repository::<Invoice>().fetch_by_id(id).await?;
        if current.issued.source != issued.source
            || current
                .credit_notes
                .iter()
                .any(|note| note.issue_date < issued.issue_date)
        {
            return Err(Error::InvalidValue(
                "invoice source or issue date conflicts with its records".into(),
            ));
        }

        sqlx::query(
            "UPDATE issued_invoices SET reference = $2, customer = $3, activity = $4, issue_date = $5,
                    due_date = $6, lines = $7, net = $8, vat = $9, gross = $10, sales_channel = $11
             WHERE id = $1 AND cancelled_on IS NULL",
        )
        .bind(id)
        .bind(&issued.reference)
        .bind(&issued.customer)
        .bind(&issued.activity)
        .bind(issued.issue_date)
        .bind(issued.due_date)
        .bind(&issued.lines)
        .bind(issued.net)
        .bind(issued.vat)
        .bind(issued.gross)
        .bind(&issued.sales_channel)
        .execute(transaction.executor())
        .await
        .map_err(|error| {
            if error.as_database_error().is_some_and(|e| e.is_unique_violation()) {
                Error::InvalidValue("duplicate invoice".into())
            } else {
                Error::from(error)
            }
        })?;

        let before = &current.issued;
        if before.reference != issued.reference
            || before.customer != issued.customer
            || before.activity != issued.activity
            || before.issue_date != issued.issue_date
            || before.sales_channel != issued.sales_channel
        {
            let reason = NonBlank::new("Invoice correction")?;
            for &receipt_id in &current.receipt_ids {
                let mut receipt = transaction.repository::<Receipt>().fetch_by_id(receipt_id).await?.data;
                receipt.customer.clone_from(&issued.customer);
                if receipt.nature == before.activity {
                    receipt.nature.clone_from(&issued.activity);
                }
                receipt.activity.clone_from(&issued.activity);
                receipt.reference = Some(issued.reference.clone());
                receipt.issue_date = Some(issued.issue_date);
                if before.sales_channel != issued.sales_channel {
                    receipt.origin = issued.sales_channel.as_ref().unwrap_or(&issued.source).clone();
                }
                transaction
                    .repository::<Receipt>()
                    .append(&receipt, Some((receipt_id, &reason)))
                    .await?;
            }
        }
        let record = transaction.repository::<Invoice>().checked(id).await?;
        transaction.commit().await?;
        Ok(record)
    }

    /// Withdraws a payment from the active book and releases the bank movement.
    /// Fails with [Error::NotFound] if the invoice has no such active payment.
    pub async fn cancel_payment(mut self, id: InvoiceId, receipt: ReceiptId) -> Result<Record<Invoice>, Error> {
        let mut transaction = self.begin_with(IsolationLevel::Serializable).await?;
        transaction.repository::<Invoice>().withdraw(id, Some(receipt)).await?;
        let invoice = transaction.repository::<Invoice>().fetch_by_id(id).await?;
        transaction.commit().await?;
        Ok(invoice)
    }

    /// Withdraws an invoice and all its payments from current totals. Filed returns and
    /// documents keep their records. Fails with [Error::NotFound] for an unknown invoice.
    pub async fn cancel(mut self, id: InvoiceId) -> Result<(), Error> {
        let mut transaction = self.begin_with(IsolationLevel::Serializable).await?;
        transaction.repository::<Invoice>().withdraw(id, None).await?;
        sqlx::query("UPDATE issued_invoices SET cancelled_on = current_date WHERE id = $1 AND cancelled_on IS NULL RETURNING id")
            .bind(id)
            .fetch_optional(transaction.executor())
            .await?
            .ok_or(Error::NotFound)?;
        transaction.commit().await?;
        Ok(())
    }

    async fn withdraw(mut self, id: InvoiceId, receipt: Option<ReceiptId>) -> Result<(), Error> {
        let ids = sqlx::query_scalar::<_, i64>(
            "UPDATE invoice_payments SET cancelled_on = current_date
             WHERE invoice_id = $1 AND cancelled_on IS NULL AND ($2::bigint IS NULL OR receipt_id = $2)
             RETURNING receipt_id",
        )
        .bind(id)
        .bind(receipt)
        .fetch_all(self.executor())
        .await?;
        if receipt.is_some() && ids.is_empty() {
            return Err(Error::NotFound);
        }
        sqlx::query("UPDATE bank_movements SET receipt_id = NULL WHERE receipt_id = ANY($1)")
            .bind(ids)
            .execute(self.executor())
            .await?;
        Ok(())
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
            InvoicePayment::Balance {
                key,
                collection_date,
                payment_method,
                gross,
            } => {
                let previous = sqlx::query_as::<_, Record<Receipt>>(
                    "SELECT r.* FROM invoice_payments p
                     JOIN receipt_entries r ON r.initial_id = p.receipt_id WHERE payment_key = $1",
                )
                .bind(&key)
                .fetch_optional(transaction.executor())
                .await?;
                if let Some(previous) = previous {
                    if invoice.receipt_ids.contains(&previous.id)
                        && previous.collection_date == collection_date
                        && previous.payment_method == payment_method
                        && previous.gross == gross
                    {
                        return Ok(invoice);
                    }
                    return Err(Error::InvalidValue("payment key already used".into()));
                }
                transaction
                    .repository::<Invoice>()
                    .collect_balance(
                        id,
                        InvoiceCollection {
                            collection_date,
                            payment_method,
                        },
                        gross,
                        Some(key),
                    )
                    .await?;
                let record = transaction.repository::<Invoice>().fetch_by_id(id).await?;
                transaction.commit().await?;
                return Ok(record);
            }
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
