//! Payments still available for reconciliation.

use acebau_unit::{Decimal, Price};
use sqlx::{FromRow, Row, postgres::PgRow};
use time::Date;

use crate::{
    Connection, Error, View,
    models::{Authority, DeclarationId, PurchaseId, ReceiptId},
    types::NonBlank,
};

/// An unmatched payment. Its date is the collection, purchase payment or settlement date.
/// Euro credits are positive and debits negative.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize),
    serde(tag = "kind", rename_all = "snake_case")
)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub enum BankCandidate {
    Receipt {
        id: ReceiptId,
        date: Date,
        amount: Price,
        customer: NonBlank,
        reference: Option<NonBlank>,
    },
    Purchase {
        id: PurchaseId,
        date: Date,
        amount: Price,
        supplier: NonBlank,
        reference: NonBlank,
    },
    Settlement {
        id: DeclarationId,
        date: Date,
        amount: Price,
        authority: Authority,
        period: Date,
    },
}

impl BankCandidate {
    pub(super) fn amount(&self) -> Price {
        match self {
            Self::Receipt { amount, .. } | Self::Purchase { amount, .. } | Self::Settlement { amount, .. } => *amount,
        }
    }
}

impl FromRow<'_, PgRow> for BankCandidate {
    fn from_row(row: &PgRow) -> Result<Self, sqlx::Error> {
        let date = row.try_get("date")?;
        let amount = row.try_get("amount")?;

        match row.try_get("kind")? {
            "receipt" => Ok(Self::Receipt {
                id: row.try_get("id")?,
                date,
                amount,
                customer: row.try_get("party")?,
                reference: row.try_get("reference")?,
            }),
            "purchase" => Ok(Self::Purchase {
                id: row.try_get("id")?,
                date,
                amount,
                supplier: row.try_get("party")?,
                reference: row.try_get("reference")?,
            }),
            "settlement" => Ok(Self::Settlement {
                id: row.try_get("id")?,
                date,
                amount,
                authority: row.try_get("authority")?,
                period: row.try_get("period")?,
            }),
            _ => Err(sqlx::Error::ColumnDecode {
                index: "kind".to_owned(),
                source: "unknown payment kind".into(),
            }),
        }
    }
}

impl<C: Connection> View<BankCandidate> for C {
    type Filter = Option<Decimal>;

    async fn find(&mut self, amount: Self::Filter) -> Result<Vec<BankCandidate>, Error> {
        Ok(sqlx::query_as(
            "WITH candidates AS (
                SELECT 'receipt' AS kind, r.id, r.collection_date AS date, r.gross AS amount,
                       r.customer AS party, coalesce(r.reference, i.reference) AS reference,
                       NULL::authority AS authority, NULL::date AS period
                FROM receipts r
                LEFT JOIN invoice_payments p ON p.receipt_id = r.id
                LEFT JOIN issued_invoices i ON i.id = p.invoice_id
                WHERE NOT EXISTS (SELECT FROM bank_movements WHERE receipt_id = r.id)
                UNION ALL
                SELECT 'purchase', p.id, p.payment_date, -p.gross, p.supplier, p.reference, NULL, NULL
                FROM purchases p
                WHERE NOT EXISTS (SELECT FROM bank_movements WHERE purchase_id = p.id)
                UNION ALL
                SELECT 'settlement', d.id, coalesce(d.payment_date, d.credit_date), -d.amount,
                       NULL, NULL, d.authority, d.period
                FROM declarations d
                WHERE d.status IN ('paid', 'credit_received')
                  AND NOT EXISTS (SELECT FROM bank_movements WHERE declaration_id = d.id)
             )
             SELECT * FROM candidates WHERE $1::numeric IS NULL OR amount = $1 ORDER BY kind, id",
        )
        .bind(amount)
        .fetch_all(self.executor())
        .await?)
    }
}

#[cfg(test)]
mod tests {
    use sqlx::PgPool;

    use super::*;
    use crate::{Database, testing::assert_view_contract};

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn filters_unused_payments_by_exact_amount(pool: PgPool) {
        let receipts = sqlx::query_as::<_, BankCandidate>(
            "INSERT INTO receipt_entries
             (collection_date, customer, origin, nature, activity, payment_method, net, vat, gross)
             VALUES ('2030-01-02', 'Orbit', 'Shop', 'Sale', 'Print', 'Card', 12.001, 0, 12.001),
                    ('2030-01-01', 'Lodge', 'Shop', 'Sale', 'Print', 'Card', 12, 0, 12)
             RETURNING 'receipt' AS kind, id, collection_date AS date, customer AS party, reference, gross AS amount",
        )
        .fetch_all(&pool)
        .await
        .unwrap();

        let mut database = Database::from(pool);

        assert_view_contract(&mut database, &receipts, Some(Decimal::from(12)), &receipts[1..]).await;
    }
}
