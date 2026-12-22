//! Monthly returns and the book entries supporting them.

use std::collections::HashSet;

use acebau_unit::Price;
use sqlx::FromRow;
use time::Date;

use crate::{
    Connection, Error, Executor, Handle, Identity, IsolationLevel, ReadOnlyRepository, Record,
    handle::AsRepository,
    models::{FileId, PaidPurchase, PurchaseId, Receipt},
    types::NonBlank,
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

/// The first day of a month. Omit it for the current year and years with book entries.
#[derive(Debug)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct DeclarationMonth {
    pub period: Option<Date>,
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

/// The figures submitted to the authority. A negative balance represents a VAT credit.
#[derive(Debug)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct Filing {
    pub filing_date: Date,
    pub amount: Price,
    pub figures: Vec<DeclaredFigure>,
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
    pub payment_date: Option<Date>,
    pub credit_date: Option<Date>,
    pub filing_receipt_ids: Vec<FileId>,
    pub payment_proof_ids: Vec<FileId>,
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

/// Collections and deductions contributing to a return.
#[derive(Debug)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct SupportingLines {
    pub receipts: Vec<ReceiptRecord>,
    pub purchases: Vec<Deduction>,
}

#[derive(Debug, FromRow, PartialEq, Eq)]
struct Entries {
    receipt_entries: Vec<i64>,
    purchase_entries: Vec<i64>,
}

impl Entries {
    async fn lines(&self, connection: &mut impl Connection) -> Result<SupportingLines, Error> {
        let receipts = sqlx::query_as("SELECT * FROM receipt_entries WHERE entry_id = ANY($1) ORDER BY id")
            .bind(&self.receipt_entries)
            .fetch_all(connection.executor())
            .await?;

        let purchases = sqlx::query_as("SELECT * FROM purchase_entries WHERE entry_id = ANY($1) ORDER BY id")
            .bind(&self.purchase_entries)
            .fetch_all(connection.executor())
            .await?;

        Ok(SupportingLines { receipts, purchases })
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
    /// Opens both returns without changing existing ones. Fails with [Error::InvalidValue]
    /// unless the period starts on the first day of the month.
    pub async fn prepare(mut self, month: DeclarationMonth) -> Result<Vec<DeclarationRecord>, Error> {
        if month.period.is_some_and(|date| date.day() != 1 || date.year() < 1) {
            return Err(Error::InvalidValue("expected the first day of the month".into()));
        }

        let mut transaction = self.begin().await?;

        sqlx::query(
            "WITH dates(day) AS (
                SELECT current_date
                UNION ALL SELECT unnest(ARRAY[collection_date, vat_date]) FROM receipts
                UNION ALL SELECT unnest(ARRAY[payment_date, deduction_month]) FROM purchases
            ), years AS (
                SELECT DISTINCT date_trunc('year', day::timestamp) AS start
                FROM dates WHERE $1::date IS NULL AND day BETWEEN date '0001-01-01' AND current_date
            ), months AS (
                SELECT generate_series(start, least(start + interval '11 months', current_date), interval '1 month') AS period
                FROM years
                UNION ALL SELECT $1 WHERE $1 IS NOT NULL
            )
            INSERT INTO monthly_returns (period, authority)
            SELECT period, unnest(enum_range(NULL::authority)) FROM months ORDER BY 1, 2
            ON CONFLICT DO NOTHING",
        )
        .bind(month.period)
        .execute(transaction.executor())
        .await?;

        let records = transaction.repository::<Declaration>().find(month.period).await?;

        transaction.commit().await?;

        Ok(records)
    }

    /// Preserves the declared amounts and supporting lines. Fails with [Error::NotFound] for an
    /// unknown return or [Error::InvalidValue] for a duplicate filing, filing before the period,
    /// repeated field or Urssaf credit.
    pub async fn file(mut self, id: DeclarationId, filing: Filing) -> Result<DeclarationRecord, Error> {
        let mut transaction = self.begin_with(IsolationLevel::RepeatableRead).await?;
        let declaration = transaction.repository::<Declaration>().fetch_by_id(id).await?;
        let mut fields = HashSet::new();

        if declaration.status != DeclarationStatus::Preparing
            || filing.filing_date < declaration.period
            || (declaration.authority == Authority::Urssaf && filing.amount < Price::from_euros(0))
            || !filing.figures.iter().all(|figure| fields.insert(&figure.field))
        {
            return Err(Error::InvalidValue("invalid filing".into()));
        }

        sqlx::query(
            "UPDATE monthly_returns r SET filing_date = $2, amount = $3, figures = $4,
                     receipt_entries = s.receipt_entries, purchase_entries = s.purchase_entries
                     FROM declaration_sources s WHERE r.id = $1 AND s.id = r.id",
        )
        .bind(id)
        .bind(filing.filing_date)
        .bind(filing.amount)
        .bind(filing.figures)
        .execute(transaction.executor())
        .await?;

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

        let current = sqlx::query_as::<_, Entries>("SELECT * FROM declaration_sources WHERE id = $1")
            .bind(id)
            .fetch_one(transaction.executor())
            .await?;

        let filed =
            sqlx::query_as::<_, Entries>("SELECT * FROM monthly_returns WHERE id = $1 AND filing_date IS NOT NULL")
                .bind(id)
                .fetch_optional(transaction.executor())
                .await?;

        let sources_changed = filed.as_ref().is_some_and(|entries| entries != &current);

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
