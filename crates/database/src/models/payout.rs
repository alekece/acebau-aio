//! Evidence for the difference between a Shopify customer's payment and the net bank credit.

use std::collections::BTreeMap;

use acebau_financial::payout::{Payout, PayoutExport};
use time::Date;

use super::{BankMovement, BankMovementId};
use crate::{Connection, Error, Executor, Handle, IsolationLevel, Record, handle::AsRepository};

#[derive(Debug)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct PayoutCredit {
    pub id: BankMovementId,
    pub booked_on: Date,
    pub description: String,
}

#[derive(Debug)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct PayoutMatch {
    pub payout: Payout,
    /// Absent if already linked, ambiguous or without a matching Shopify credit.
    pub credit: Option<PayoutCredit>,
}

#[derive(Debug)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct PayoutPreview {
    pub transactions: Vec<PayoutMatch>,
    pub skipped: usize,
}

impl PayoutPreview {
    /// Proposes a credit only for a unique match in both directions within a week of the payout.
    pub async fn read(database: &mut impl Connection, export: PayoutExport) -> Result<Self, Error> {
        let payouts = export.payouts;
        let mut matches: BTreeMap<String, PayoutCredit> = sqlx::query_as::<_, (String, BankMovementId, Date, String)>(
            "WITH matches AS (
                SELECT p.payout, m.id, m.booked_on, m.description,
                       count(*) OVER (PARTITION BY p.payout) AS credits,
                       count(*) OVER (PARTITION BY m.id) AS payouts
                FROM unnest($1::text[], $2::date[], $3::numeric[]) AS p(payout, sent, net)
                JOIN bank_movements m ON m.currency = 'EUR' AND m.amount = p.net
                    AND m.booked_on BETWEEN p.sent AND p.sent + 7 AND m.description ILIKE '%shopify%'
                    AND num_nonnulls(m.category, m.receipt_id, m.purchase_id, m.declaration_id, m.payout_id) = 0
                WHERE NOT EXISTS (SELECT FROM bank_movements WHERE payout_id = p.payout)
             )
             SELECT payout, id, booked_on, description FROM matches WHERE credits = 1 AND payouts = 1",
        )
        .bind(export.totals.keys().map(|(id, _)| id).collect::<Vec<_>>())
        .bind(export.totals.keys().map(|(_, day)| *day).collect::<Vec<_>>())
        .bind(export.totals.values().copied().collect::<Vec<_>>())
        .fetch_all(database.executor())
        .await?
        .into_iter()
        .map(|(key, id, booked_on, description)| {
            (
                key,
                PayoutCredit {
                    id,
                    booked_on,
                    description,
                },
            )
        })
        .collect();

        Ok(Self {
            transactions: payouts
                .into_iter()
                .map(|payout| PayoutMatch {
                    credit: matches.remove(&payout.id),
                    payout,
                })
                .collect(),
            skipped: export.skipped,
        })
    }
}

impl<C: Connection> Handle<'_, C, BankMovement, AsRepository> {
    /// Confirms one previewed match without creating a receipt or changing the statement balance.
    /// Fails with [Error::InvalidValue] if the credit and payout no longer uniquely match.
    pub async fn attach_payout(
        mut self,
        id: BankMovementId,
        key: &str,
        export: PayoutExport,
    ) -> Result<Record<BankMovement>, Error> {
        let mut transaction = self.begin_with(IsolationLevel::Serializable).await?;
        let preview = PayoutPreview::read(&mut transaction, export).await?;

        let payout = preview
            .transactions
            .into_iter()
            .find(|row| row.payout.id == key && row.credit.as_ref().is_some_and(|credit| credit.id == id))
            .ok_or_else(|| Error::InvalidValue("the payout has no unique matching credit".into()))?
            .payout;

        let movement = sqlx::query_as(
            "UPDATE bank_movements SET payout_id = $2, payout_order = $3, payout_date = $4,
                                       payout_gross = $5, payout_fee = $6 WHERE id = $1 RETURNING *",
        )
        .bind(id)
        .bind(payout.id)
        .bind(payout.order)
        .bind(payout.date)
        .bind(payout.gross)
        .bind(payout.fee)
        .fetch_one(transaction.executor())
        .await?;

        transaction.commit().await?;

        Ok(movement)
    }

    /// Removes the payout breakdown. A linked receipt must first be unlinked so it still balances.
    /// Fails with [Error::InvalidValue] for a missing or reconciled payout.
    pub async fn detach_payout(mut self, id: BankMovementId) -> Result<Record<BankMovement>, Error> {
        sqlx::query_as(
            "UPDATE bank_movements SET payout_id = NULL, payout_order = NULL, payout_date = NULL,
                        payout_gross = NULL, payout_fee = NULL
                        WHERE id = $1 AND payout_id IS NOT NULL AND receipt_id IS NULL RETURNING *",
        )
        .bind(id)
        .fetch_optional(self.executor())
        .await?
        .ok_or_else(|| Error::InvalidValue("no unmatched payout on this movement".into()))
    }
}
