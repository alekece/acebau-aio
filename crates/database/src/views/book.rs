use derive_where::derive_where;
use sqlx::FromRow;
use time::Date;

use crate::{
    Connection, Error, Handle, Identity, IsolationLevel, Record, View,
    handle::AsView,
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
        Ok(filter.book_entries().fetch_all(self.executor()).await?)
    }
}

impl<C: Connection> Handle<'_, C, BookEntry<Receipt>, AsView> {
    /// The complete selection with invoice references, issue dates, corrections and exact totals.
    /// Fails with [Error::IsolationLevel] inside a transaction weaker than repeatable read.
    pub async fn with_totals(
        mut self,
        filter: ReceiptFilter,
    ) -> Result<(Vec<BookEntry<Receipt>>, ReceiptTotals), Error> {
        let mut transaction = self.begin_with(IsolationLevel::RepeatableRead).await?;
        let (_, totals) = filter.summary(&mut transaction).await?;
        let entries = transaction.view::<BookEntry<Receipt>>().find(filter).await?;

        transaction.commit().await?;

        Ok((entries, totals))
    }
}

impl<C: Connection> View<BookEntry<Purchase>> for C {
    type Filter = PurchaseFilter;

    async fn find(&mut self, filter: Self::Filter) -> Result<Vec<BookEntry<Purchase>>, Error> {
        Ok(filter.book_entries().fetch_all(self.executor()).await?)
    }
}

impl<C: Connection> Handle<'_, C, BookEntry<Purchase>, AsView> {
    /// The complete selection with its invoice and correction references and exact totals.
    /// Fails with [Error::IsolationLevel] inside a transaction weaker than repeatable read.
    pub async fn with_totals(
        mut self,
        filter: PurchaseFilter,
    ) -> Result<(Vec<BookEntry<Purchase>>, PurchaseTotals), Error> {
        let mut transaction = self.begin_with(IsolationLevel::RepeatableRead).await?;
        let (_, totals) = filter.summary(&mut transaction).await?;
        let entries = transaction.view::<BookEntry<Purchase>>().find(filter).await?;

        transaction.commit().await?;

        Ok((entries, totals))
    }
}

#[cfg(test)]
mod tests {
    use std::cmp::Reverse;

    use sqlx::PgPool;

    use super::*;
    use crate::{
        Database,
        testing::{assert_view_contract, name},
    };

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn receipts_follow_the_view_contract_and_total_only_matching_entries(pool: PgPool) {
        let mut entries = sqlx::query_as::<_, BookEntry<Receipt>>(
            "INSERT INTO receipt_entries
             (collection_date, customer, reference, origin, nature, activity, payment_method, net, vat, gross)
             VALUES ('2026-03-01', 'Alice', 'R1', 'Shop', 'Sale', 'Print', 'Card', 10, 2, 12),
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

        let (selected, totals) = database.view::<BookEntry<Receipt>>().with_totals(filter).await.unwrap();

        assert_eq!(selected, entries[1..]);
        assert_eq!(totals.gross, "12");
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn purchases_follow_the_view_contract_and_total_only_matching_entries(pool: PgPool) {
        let mut entries = sqlx::query_as::<_, BookEntry<Purchase>>(
            "INSERT INTO purchase_entries
             (supplier, reference, issue_date, payment_date, activity, category, payment_method,
              net, vat, other_taxes, gross, professional_share, vat_status, retained_vat)
             VALUES ('Paper', 'P1', '2026-03-01', '2026-03-01', 'Print', 'Paper', 'Card', 10, 2, 0, 12, 1, 'pending', 0),
                    ('Ink', 'P2', '2026-03-01', '2026-03-02', NULL, 'Ink', 'Card', 20, 4, 0, 24, 1, 'pending', 0)
             RETURNING *, reference AS invoice_reference, ARRAY[]::bigint[] AS evidence_ids",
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

        assert_view_contract(&mut database, &entries, filter.clone(), &entries[..1]).await;

        let (selected, totals) = database
            .view::<BookEntry<Purchase>>()
            .with_totals(filter)
            .await
            .unwrap();

        assert_eq!(selected, entries[..1]);
        assert_eq!(totals.gross, "24");
    }
}
