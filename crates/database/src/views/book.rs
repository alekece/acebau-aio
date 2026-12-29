use derive_where::derive_where;
use sqlx::FromRow;
use time::Date;

use crate::{
    Connection, Error, Identity, Record, SummarizedView, View,
    models::{Purchase, PurchaseFilter, PurchaseTotals, Receipt, ReceiptFilter, ReceiptTotals},
    types::NonBlank,
};

/// The current entry in a book, with the original record identifier, invoice reference
/// and the date and reason of the latest correction, if any.
#[derive(FromRow)]
#[derive_where(Debug, Clone, PartialEq, Eq; E, E::Id)]
pub struct BookEntry<E: Identity> {
    #[sqlx(flatten)]
    pub record: Record<E>,
    pub invoice_reference: Option<NonBlank>,
    pub entry_id: i64,
    pub recorded_on: Date,
    pub reason: Option<NonBlank>,
}

impl<C: Connection> View<BookEntry<Receipt>> for C {
    type Filter = ReceiptFilter;

    async fn find(&mut self, filter: Self::Filter) -> Result<Vec<BookEntry<Receipt>>, Error> {
        Ok(filter.book_entries(None).fetch_all(self.executor()).await?)
    }
}

impl<C: Connection> SummarizedView<BookEntry<Receipt>> for C {
    type Summary = ReceiptTotals;

    async fn summarize(&mut self, filter: &Self::Filter) -> Result<Self::Summary, Error> {
        let (_, totals) = filter.summary(self).await?;

        Ok(totals)
    }
}

impl<C: Connection> View<BookEntry<Purchase>> for C {
    type Filter = PurchaseFilter;

    async fn find(&mut self, filter: Self::Filter) -> Result<Vec<BookEntry<Purchase>>, Error> {
        Ok(filter.book_entries().fetch_all(self.executor()).await?)
    }
}

impl<C: Connection> SummarizedView<BookEntry<Purchase>> for C {
    type Summary = PurchaseTotals;

    async fn summarize(&mut self, filter: &Self::Filter) -> Result<Self::Summary, Error> {
        let (_, totals) = filter.summary(self).await?;

        Ok(totals)
    }
}

#[cfg(test)]
mod tests {
    use std::cmp::Reverse;

    use acebau_unit::WidePrice;
    use sqlx::PgPool;

    use super::*;
    use crate::{
        Database,
        testing::{assert_summary_contract, assert_view_contract, name},
        types::NonNegative,
    };

    fn total(amount: &str) -> NonNegative<WidePrice> {
        NonNegative::new(amount.parse().unwrap()).unwrap()
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn receipts_follow_the_view_contract_and_total_only_matching_entries(pool: PgPool) {
        let mut entries = sqlx::query_as::<_, BookEntry<Receipt>>(
            "INSERT INTO receipt_entries
             (collection_date, customer, reference, origin, nature, activity, payment_method, net, vat, gross)
             VALUES ('2026-03-01', 'Alice', 'R1', 'Shop', 'Sale', 'Print', 'Card', 10, 2, 12),
                    ('2026-02-28', 'Chris', 'R3', 'Shop', 'Sale', 'Print', 'Card', 10.05, 2.01, 12.06),
                    ('2026-03-02', 'Bob', 'R2', 'Shop', 'Sale', 'Design', 'Card', 20, 4, 24)
             RETURNING *, reference AS invoice_reference",
        )
        .fetch_all(&pool)
        .await
        .unwrap();

        entries.sort_by_key(|entry| Reverse(entry.record.collection_date));

        let mut database = Database::from(pool);
        let filter = ReceiptFilter {
            activity: Some(name("Print")),
            ..Default::default()
        };

        assert_view_contract(&mut database, &entries, filter.clone(), &entries[1..]).await;

        assert_summary_contract(
            &mut database,
            filter,
            &entries[1..],
            ReceiptTotals {
                net: total("20.05"),
                vat: total("4.01"),
                gross: total("24.06"),
            },
        )
        .await;

        assert_summary_contract::<BookEntry<Receipt>, _, _>(
            &mut database,
            ReceiptFilter {
                from: Some(Date::MAX),
                ..Default::default()
            },
            &[],
            ReceiptTotals {
                net: total("0"),
                vat: total("0"),
                gross: total("0"),
            },
        )
        .await;
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn purchases_follow_the_view_contract_and_total_only_matching_entries(pool: PgPool) {
        let mut entries = sqlx::query_as::<_, BookEntry<Purchase>>(
            "INSERT INTO purchase_entries
             (supplier, reference, issue_date, payment_date, activity, category, payment_method,
              net, vat, other_taxes, gross, professional_share, vat_status, retained_vat)
             VALUES ('Paper', 'P1', '2026-03-01', '2026-03-01', 'Print', 'Paper', 'Card', 10, 2, 0, 12, 1, 'pending', 0),
                    ('Pen', 'P3', '2026-03-01', '2026-03-03', NULL, 'Pen', 'Card', 10, 2, 0, 12, 1, 'pending', 0),
                    ('Ink', 'P2', '2026-03-01', '2026-03-02', NULL, 'Ink', 'Card', 20, 4, 0, 24, 1, 'pending', 0)
             RETURNING *, reference AS invoice_reference, ARRAY[]::bigint[] AS evidence_ids, NULL::date AS claimed_month,
                       vat_status AS review_status, retained_vat AS proposed_vat",
        )
        .fetch_all(&pool)
        .await
        .unwrap();

        entries.sort_by_key(|entry| Reverse(entry.record.payment.payment_date));

        let mut database = Database::from(pool);
        let filter = PurchaseFilter {
            shared: Some(true),
            ..Default::default()
        };

        assert_view_contract(&mut database, &entries, filter.clone(), &entries[..2]).await;

        assert_summary_contract(
            &mut database,
            filter,
            &entries[..2],
            PurchaseTotals {
                net: Some(total("30")),
                vat: Some(total("6")),
                gross: total("36"),
                other_taxes: total("0"),
                retained_vat: total("0"),
            },
        )
        .await;

        assert_summary_contract::<BookEntry<Purchase>, _, _>(
            &mut database,
            PurchaseFilter {
                from: Some(Date::MAX),
                ..Default::default()
            },
            &[],
            PurchaseTotals {
                net: Some(total("0")),
                vat: Some(total("0")),
                gross: total("0"),
                other_taxes: total("0"),
                retained_vat: total("0"),
            },
        )
        .await;
    }
}
