//! Imported bank movements and the owner's decisions about them.

use std::collections::BTreeMap;

use acebau_financial::statement::{CurrencyCode, Iban};
use acebau_unit::{Decimal, Price};
use sqlx::{FromRow, Row, postgres::PgRow};
use time::Date;

use crate::{
    Connection, Error, Executor, Handle, Identity, IsolationLevel, ReadOnlyRepository, Record,
    handle::AsRepository,
    models::{
        Declaration, DeclarationId, DeclarationStatus, FileId, Invoice, InvoiceCollection, InvoiceId, PaidPurchase,
        Purchase, PurchaseId, Receipt, ReceiptId,
    },
    types::{NonBlank, Positive},
    views::BankCandidate,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, sqlx::Type)]
#[sqlx(transparent)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize), serde(transparent))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct BankMovementId(pub i64);

/// A movement that leaves business income unchanged.
#[derive(Debug, Clone, Copy, PartialEq, Eq, sqlx::Type)]
#[sqlx(type_name = "bank_category", rename_all = "snake_case")]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "snake_case")
)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub enum BankCategory {
    Ignored,
    ReserveTransfer,
    OwnerWithdrawal,
    OwnerContribution,
}

/// A manual decision about the full amount. A settlement names a paid return or a VAT credit received.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "snake_case")
)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub enum BankClassification {
    Unclassified,
    Category(BankCategory),
    Receipt(ReceiptId),
    Purchase(PurchaseId),
    Settlement(DeclarationId),
}

impl FromRow<'_, PgRow> for BankClassification {
    fn from_row(row: &PgRow) -> Result<Self, sqlx::Error> {
        let category = row.try_get("category")?;
        let receipt = row.try_get("receipt_id")?;
        let purchase = row.try_get("purchase_id")?;
        let settlement = row.try_get("declaration_id")?;

        match (category, receipt, purchase, settlement) {
            (None, None, None, None) => Ok(Self::Unclassified),
            (Some(category), None, None, None) => Ok(Self::Category(category)),
            (None, Some(id), None, None) => Ok(Self::Receipt(id)),
            (None, None, Some(id), None) => Ok(Self::Purchase(id)),
            (None, None, None, Some(id)) => Ok(Self::Settlement(id)),
            _ => Err(sqlx::Error::ColumnDecode {
                index: "category".to_owned(),
                source: "a bank movement has at most one classification".into(),
            }),
        }
    }
}

/// A statement row and its current classification.
#[derive(Debug, FromRow)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct BankMovement {
    pub file_id: FileId,
    pub page: i32,
    pub row_number: i32,
    #[sqlx(try_from = "String")]
    pub iban: Iban,
    #[sqlx(try_from = "String")]
    pub currency: CurrencyCode,
    pub booked_on: Date,
    pub description: String,
    /// Credits are positive and debits negative, including fees.
    #[cfg_attr(feature = "utoipa", schema(value_type = String))]
    pub amount: Decimal,
    #[cfg_attr(feature = "utoipa", schema(value_type = Option<String>))]
    pub fee: Option<Decimal>,
    #[cfg_attr(feature = "utoipa", schema(value_type = String))]
    pub balance: Decimal,
    /// The confirmed Shopify Payments transaction behind this net credit.
    pub payout_id: Option<String>,
    pub payout_order: Option<String>,
    pub payout_date: Option<Date>,
    #[cfg_attr(feature = "utoipa", schema(value_type = Option<String>))]
    pub payout_gross: Option<Decimal>,
    #[cfg_attr(feature = "utoipa", schema(value_type = Option<String>))]
    pub payout_fee: Option<Decimal>,
    #[sqlx(flatten)]
    pub classification: BankClassification,
}

impl Identity for BankMovement {
    type Id = BankMovementId;
    const TABLE: &'static str = "bank_movements";
    const ORDER_BY: &'static str = "booked_on DESC, iban, currency, position DESC";
}

impl BankMovement {
    pub(crate) fn euros(&self) -> Option<Decimal> {
        (self.currency == CurrencyCode::EUR).then_some(self.payout_gross.unwrap_or(self.amount))
    }

    pub(super) fn check_amount(&self, euros: Decimal) -> Result<(), Error> {
        if self.euros() != Some(euros) {
            return Err(Error::InvalidValue("the payment must balance the bank movement".into()));
        }

        Ok(())
    }
}

/// Two unclassified movements with a unique, shared transfer reference.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct BankTransfer {
    pub debit: BankMovementId,
    pub credit: BankMovementId,
}

impl BankTransfer {
    fn pairs(movements: &[Record<BankMovement>]) -> Vec<Self> {
        let mut groups = BTreeMap::new();

        for row in movements {
            let Some((_, reference)) = row.description.rsplit_once("Référence :") else {
                continue;
            };
            let reference = reference.trim();

            if reference.is_empty() || row.payout_id.is_some() || row.amount == Decimal::ZERO {
                continue;
            }

            groups
                .entry((row.booked_on, &row.currency, row.amount.abs(), reference))
                .or_insert_with(Vec::new)
                .push(row);
        }

        groups
            .into_values()
            .filter_map(|group| {
                let [a, b] = group.as_slice() else { return None };
                if a.iban == b.iban || a.amount != -b.amount {
                    return None;
                }
                let (debit, credit) = if a.amount < Decimal::ZERO { (a, b) } else { (b, a) };

                Some(Self {
                    debit: debit.id,
                    credit: credit.id,
                })
            })
            .collect()
    }
}

/// Limits on statement rows across all imported accounts.
#[derive(Default, Debug)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::IntoParams), into_params(parameter_in = Query))]
pub struct BankMovementFilter {
    pub iban: Option<Iban>,
    pub currency: Option<CurrencyCode>,
    /// Literal text in the description, ignoring case.
    pub search: Option<NonBlank>,
    pub unclassified: Option<bool>,
    pub receipt_id: Option<ReceiptId>,
    pub purchase_id: Option<PurchaseId>,
    pub declaration_id: Option<DeclarationId>,
}

impl<C: Connection> ReadOnlyRepository<BankMovement> for C {
    type Filter = BankMovementFilter;

    async fn find(&mut self, filter: BankMovementFilter) -> Result<Vec<Record<BankMovement>>, Error> {
        Ok(sqlx::query_as(
            "SELECT * FROM bank_movements
             WHERE ($1::text IS NULL OR iban = $1) AND ($2::text IS NULL OR currency = $2)
               AND ($3::text IS NULL OR strpos(lower(description), lower($3)) > 0)
               AND ($4::boolean IS NULL OR (num_nonnulls(category, receipt_id, purchase_id, declaration_id) = 0) = $4)
               AND ($5::bigint IS NULL OR receipt_id = $5)
               AND ($6::bigint IS NULL OR purchase_id = $6)
               AND ($7::bigint IS NULL OR declaration_id = $7)
             ORDER BY booked_on DESC, iban, currency, position DESC",
        )
        .bind(filter.iban.as_ref().map(Iban::as_str))
        .bind(filter.currency.as_ref().map(CurrencyCode::as_str))
        .bind(filter.search)
        .bind(filter.unclassified)
        .bind(filter.receipt_id)
        .bind(filter.purchase_id)
        .bind(filter.declaration_id)
        .fetch_all(self.executor())
        .await?)
    }
}

impl<C: Connection> Handle<'_, C, BankMovement, AsRepository> {
    /// Unambiguous internal transfers between two imported accounts.
    pub async fn transfer_pairs(self) -> Result<Vec<BankTransfer>, Error> {
        let rows = self
            .find(BankMovementFilter {
                unclassified: Some(true),
                ..Default::default()
            })
            .await?;

        Ok(BankTransfer::pairs(&rows))
    }

    /// Classifies both movements or neither. Returns [Error::InvalidValue] when the
    /// accounts, reference, date and amounts no longer identify a unique pair.
    pub async fn classify_transfer(mut self, pair: BankTransfer) -> Result<(), Error> {
        let mut transaction = self.begin_with(IsolationLevel::Serializable).await?;
        let pairs = transaction.repository::<BankMovement>().transfer_pairs().await?;

        if !pairs.contains(&pair) {
            return Err(Error::InvalidValue("the transfer is no longer available".into()));
        }

        for id in [pair.debit, pair.credit] {
            transaction
                .repository::<BankMovement>()
                .classify(id, BankClassification::Category(BankCategory::ReserveTransfer))
                .await?;
        }

        transaction.commit().await?;

        Ok(())
    }

    /// All unused payments that balance this movement. Classified movements have no candidates.
    /// Fails with [Error::NotFound] for an unknown movement or [Error::IsolationLevel] inside a
    /// transaction weaker than repeatable read.
    pub async fn candidates(mut self, id: BankMovementId) -> Result<Vec<BankCandidate>, Error> {
        let mut transaction = self.begin_with(IsolationLevel::RepeatableRead).await?;
        let movement = transaction.repository::<BankMovement>().fetch_by_id(id).await?;

        let mut candidates = match (movement.classification, movement.euros()) {
            (BankClassification::Unclassified, Some(amount)) => {
                transaction.view::<BankCandidate>().find(Some(amount)).await?
            }
            _ => Vec::new(),
        };

        if movement.payout_id.is_some() {
            candidates.retain(BankCandidate::is_collection);
        }

        transaction.commit().await?;

        Ok(candidates)
    }

    /// Collects the full remaining invoice balance on the credit date and matches the new receipt.
    /// Fails with [Error::NotFound] for a missing movement or [Error::InvalidValue] if the credit
    /// is already classified or its amount no longer settles the invoice.
    pub async fn collect_invoice(
        mut self,
        id: BankMovementId,
        invoice_id: InvoiceId,
        payment_method: NonBlank,
    ) -> Result<Record<BankMovement>, Error> {
        let mut transaction = self.begin_with(IsolationLevel::Serializable).await?;
        let movement = transaction.repository::<BankMovement>().fetch_by_id(id).await?;

        if movement.classification != BankClassification::Unclassified {
            return Err(Error::InvalidValue("credit already matched".into()));
        }

        let amount = movement
            .euros()
            .ok_or_else(|| Error::InvalidValue("not a euro credit".into()))?;
        let payment = InvoiceCollection {
            collection_date: movement.booked_on,
            payment_method,
        };

        let receipt = transaction
            .repository::<Invoice>()
            .collect_balance(invoice_id, payment, Positive::new(Price::from_euros(amount))?, None)
            .await?;

        let matched = transaction
            .repository::<BankMovement>()
            .classify(id, BankClassification::Receipt(receipt))
            .await?;

        transaction.commit().await?;

        Ok(matched)
    }

    /// Records a purchase and matches it to an unclassified euro debit, or leaves both unchanged.
    /// Fails with [Error::NotFound] for an unknown movement or [Error::InvalidValue] for a duplicate
    /// supplier invoice, invalid amounts or VAT review, or a movement that cannot match the purchase.
    pub async fn record_purchase(
        mut self,
        id: BankMovementId,
        purchase: &PaidPurchase,
    ) -> Result<Record<Purchase>, Error> {
        let mut transaction = self.begin_with(IsolationLevel::Serializable).await?;
        let record = transaction.repository::<Purchase>().record(purchase, None).await?;

        transaction
            .repository::<BankMovement>()
            .classify(id, BankClassification::Purchase(record.id))
            .await?;

        transaction.commit().await?;

        Ok(record)
    }

    /// Changes a previously reviewed link in one step. The previous decision is retained if
    /// the movement has changed or the new classification fails any of the checks in [Self::classify].
    pub async fn reclassify(
        mut self,
        id: BankMovementId,
        previous: BankClassification,
        replacement: BankClassification,
    ) -> Result<Record<BankMovement>, Error> {
        let mut transaction = self.begin_with(IsolationLevel::Serializable).await?;
        let movement = transaction.repository::<BankMovement>().fetch_by_id(id).await?;

        if movement.classification != previous {
            return Err(Error::InvalidValue("the selected classification changed".into()));
        }

        transaction
            .repository::<BankMovement>()
            .classify(id, BankClassification::Unclassified)
            .await?;
        let updated = transaction
            .repository::<BankMovement>()
            .classify(id, replacement)
            .await?;

        transaction.commit().await?;

        Ok(updated)
    }

    /// Confirms or clears a classification. Repeating the same decision keeps the original match.
    /// Fails with [Error::NotFound] for an unknown movement or payment, or [Error::InvalidValue]
    /// for a conflicting decision, an unsettled return, an unbalanced match or an incompatible direction.
    pub async fn classify(
        mut self,
        id: BankMovementId,
        classification: BankClassification,
    ) -> Result<Record<BankMovement>, Error> {
        let mut transaction = self.begin_with(IsolationLevel::Serializable).await?;
        let movement = transaction.repository::<BankMovement>().fetch_by_id(id).await?;

        if movement.classification == classification {
            return Ok(movement);
        }

        if movement.classification != BankClassification::Unclassified
            && classification != BankClassification::Unclassified
        {
            return Err(Error::InvalidValue("clear the previous classification first".into()));
        }

        if movement.payout_id.is_some()
            && !matches!(
                classification,
                BankClassification::Unclassified | BankClassification::Receipt(_)
            )
        {
            return Err(Error::InvalidValue(
                "a platform payout can only settle a receipt".into(),
            ));
        }

        let update = match classification {
            BankClassification::Unclassified => sqlx::query_as(
                "UPDATE bank_movements SET category = NULL, receipt_id = NULL, purchase_id = NULL, declaration_id = NULL
                 WHERE id = $1 RETURNING *",
            )
            .bind(id),
            BankClassification::Category(category) => {
                if (category == BankCategory::OwnerWithdrawal && movement.amount >= Decimal::ZERO)
                    || (category == BankCategory::OwnerContribution && movement.amount <= Decimal::ZERO)
                {
                    return Err(Error::InvalidValue("wrong direction for the movement".into()));
                }

                sqlx::query_as("UPDATE bank_movements SET category = $2 WHERE id = $1 RETURNING *")
                    .bind(id)
                    .bind(category)
            }
            BankClassification::Receipt(receipt_id) => {
                let receipt = transaction.repository::<Receipt>().fetch_by_id(receipt_id).await?;

                movement.check_amount(receipt.gross.value())?;

                sqlx::query_as("UPDATE bank_movements SET receipt_id = $2 WHERE id = $1 RETURNING *")
                    .bind(id)
                    .bind(receipt_id)
            }
            BankClassification::Purchase(purchase_id) => {
                let purchase = transaction.repository::<Purchase>().fetch_by_id(purchase_id).await?;

                movement.check_amount(-purchase.payment.gross.value())?;

                sqlx::query_as("UPDATE bank_movements SET purchase_id = $2 WHERE id = $1 RETURNING *")
                    .bind(id)
                    .bind(purchase_id)
            }
            BankClassification::Settlement(declaration_id) => {
                let declaration = transaction.repository::<Declaration>().fetch_by_id(declaration_id).await?;

                let (DeclarationStatus::Paid | DeclarationStatus::CreditReceived, Some(amount)) =
                    (declaration.status, declaration.amount)
                else {
                    return Err(Error::InvalidValue("the return has no settlement".into()));
                };

                movement.check_amount(-amount.value())?;

                sqlx::query_as("UPDATE bank_movements SET declaration_id = $2 WHERE id = $1 RETURNING *")
                    .bind(id)
                    .bind(declaration_id)
            }
        };

        let record = update.fetch_one(transaction.executor()).await?;

        transaction.commit().await?;

        Ok(record)
    }
}
