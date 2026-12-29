use acebau_unit::{Decimal, Price, WidePrice};
#[cfg(feature = "serde")]
use serde::Serialize;
use time::Date;

use super::{
    Ca3Invoice, Ca3PurchaseBox, Ca3PurchaseField, Ca3Purchases, Ca3Sales, Ca3SalesBox, Ca3SalesField, Ca3SalesIssue,
    FORM_YEARS, UnresolvedPurchase, UnresolvedSale,
};
use crate::{
    Connection, Error, Executor, Handle, IsolationLevel, Record,
    handle::AsRepository,
    models::{
        Authority, BusinessSettings, Declaration, DeclarationId, SaleFacts, SaleReview, SaleSource, VatLiability,
    },
};

type DeclarationRecord = Record<Declaration>;

/// Treatment and evidence of a sale at the time of preparation.
#[derive(Debug, sqlx::Type)]
#[sqlx(type_name = "ca3_sale_input")]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct Ca3SaleInput {
    pub source: SaleSource,
    pub facts: SaleFacts,
    /// Absent for an accepted sale.
    pub issue: Option<Ca3SaleIssue>,
    /// Current receipt revisions supporting the sale, in ascending order.
    pub receipt_entries: Vec<i64>,
    /// Absent for standalone receipts and earlier returns without an invoice snapshot.
    pub invoice: Option<Ca3Invoice>,
}

/// The reason a sale needed review when the return was prepared.
#[derive(Debug, sqlx::Type)]
#[sqlx(type_name = "ca3_sale_issue")]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct Ca3SaleIssue {
    kind: Ca3SaleIssueKind,
    /// The missing or inconsistent fact when the kind is facts.
    review: Option<SaleReview>,
}

#[derive(Debug, sqlx::Type)]
#[sqlx(type_name = "text", rename_all = "snake_case")]
#[cfg_attr(feature = "serde", derive(Serialize), serde(rename_all = "snake_case"))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub enum Ca3SaleIssueKind {
    Facts,
    CreditNote,
    UnconfirmedRate,
    ConflictingDate,
    MissingInvoiceDate,
    BeforeLiability,
    PriorFiling,
    UnsupportedPeriod,
}

impl From<&Ca3SalesIssue> for Ca3SaleIssue {
    fn from(issue: &Ca3SalesIssue) -> Self {
        let kind = match issue {
            Ca3SalesIssue::Facts(_) => Ca3SaleIssueKind::Facts,
            Ca3SalesIssue::CreditNote => Ca3SaleIssueKind::CreditNote,
            Ca3SalesIssue::UnconfirmedRate => Ca3SaleIssueKind::UnconfirmedRate,
            Ca3SalesIssue::ConflictingDate => Ca3SaleIssueKind::ConflictingDate,
            Ca3SalesIssue::MissingInvoiceDate => Ca3SaleIssueKind::MissingInvoiceDate,
            Ca3SalesIssue::PriorFiling => Ca3SaleIssueKind::PriorFiling,
            Ca3SalesIssue::BeforeLiability => Ca3SaleIssueKind::BeforeLiability,
            Ca3SalesIssue::UnsupportedPeriod => Ca3SaleIssueKind::UnsupportedPeriod,
        };

        Self {
            kind,
            review: match issue {
                Ca3SalesIssue::Facts(review) => Some(*review),
                _ => None,
            },
        }
    }
}

/// Submitted balance and credit allocation on a monthly filing.
/// Lines 26 and 27 are independent of any later settlement.
#[derive(Debug, sqlx::Type)]
#[sqlx(type_name = "ca3_filing")]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct Ca3Filing {
    pub id: DeclarationId,
    pub period: Date,
    pub filing_date: Date,
    pub amount: Price,
    pub used: Option<Price>,
    pub credit: Option<Price>,
    pub refund: Option<Price>,
    pub carried: Option<Price>,
    /// Receipt of a credit without a corresponding request on line 26.
    pub unallocated_refund_date: Option<Date>,
}

impl Ca3Filing {
    pub(crate) fn fully_carried(record: &DeclarationRecord) -> bool {
        Self::filed(record).is_some_and(|filing| filing.available() == Some(-filing.amount.value()))
    }

    fn filed(record: &DeclarationRecord) -> Option<Self> {
        let figures = record.figures.as_ref()?;
        let amount = |field: &str| figures.iter().find(|f| f.field.as_str() == field).map(|f| f.amount);
        let refund = amount("26");

        Some(Self {
            id: record.id,
            period: record.period,
            filing_date: record.filing_date?,
            amount: record.amount?,
            used: amount("22"),
            credit: amount("25"),
            refund,
            unallocated_refund_date: record
                .credit_date
                .filter(|_| refund.is_none_or(|value| value <= Price::from_euros(0))),
            carried: amount("27"),
        })
    }

    fn carry_into(
        period: Date,
        filing_date: Option<Date>,
        vat_start: Option<Date>,
        previous: Option<&Self>,
    ) -> Result<Decimal, Ca3Warning> {
        if !FORM_YEARS.contains(&period.year()) {
            return Err(Ca3Warning::UnsupportedPeriod);
        }

        let start = vat_start.ok_or(Ca3Warning::UnconfirmedLiability)?;

        if (start.year(), start.month()) == (period.year(), period.month()) {
            return match previous {
                None => Ok(Decimal::ZERO),
                Some(prior) if prior.available() == Some(Decimal::ZERO) => Ok(Decimal::ZERO),
                Some(_) => Err(Ca3Warning::UncertainAllocation),
            };
        }

        if start > period {
            return Err(Ca3Warning::UnconfirmedLiability);
        }

        let prior = previous.ok_or(Ca3Warning::MissingPreviousReturn)?;

        prior
            .available()
            .filter(|_| filing_date.is_none_or(|date| prior.filing_date <= date))
            .ok_or(Ca3Warning::UncertainAllocation)
    }

    // 3310-CA3-SD, 2024–2026, lines 25–27 and 22.
    fn available(&self) -> Option<Decimal> {
        let credit = (-self.amount.value()).max(Decimal::ZERO);
        let refund = self.refund.map_or(Decimal::ZERO, Price::value);
        let carried = self.carried.map_or(Decimal::ZERO, Price::value);

        (FORM_YEARS.contains(&self.period.year())
            && self.credit.is_none_or(|amount| amount.value() == credit)
            && self.unallocated_refund_date.is_none()
            && refund.is_integer()
            && carried.is_integer()
            && refund >= Decimal::ZERO
            && carried >= Decimal::ZERO
            && refund.checked_add(carried) == Some(credit))
        .then_some(carried)
    }
}

#[derive(Debug, sqlx::Type)]
#[sqlx(type_name = "text", rename_all = "snake_case")]
#[cfg_attr(feature = "serde", derive(Serialize), serde(rename_all = "snake_case"))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub enum Ca3Warning {
    UnsupportedPeriod,
    UnconfirmedLiability,
    MissingPreviousReturn,
    UncertainAllocation,
    UnresolvedSales,
    UnresolvedPurchases,
}

/// Rounded whole euros. A negative balance is a credit. The balance is absent
/// when any input needs review, even if some subtotals are known.
#[derive(Debug, sqlx::Type)]
#[sqlx(type_name = "ca3_estimate")]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct Ca3Estimate {
    pub vat_due: Option<WidePrice>,
    pub deductible_vat: Option<WidePrice>,
    pub available_credit: Option<Price>,
    pub balance: Option<WidePrice>,
}

#[derive(Debug, sqlx::Type)]
#[sqlx(type_name = "ca3_calculation")]
pub(in crate::models) struct Calculation {
    vat_start: Option<Date>,
    vat_exempt: bool,
    sales: Vec<Ca3SalesField>,
    purchases: Vec<Ca3PurchaseField>,
    sale_inputs: Vec<Ca3SaleInput>,
    unresolved_sales: Vec<SaleSource>,
    unresolved_purchases: Vec<i64>,
    previous: Option<Ca3Filing>,
    estimate: Ca3Estimate,
    warnings: Vec<Ca3Warning>,
}

pub(in crate::models) struct Preparation {
    pub(in crate::models) calculation: Calculation,
    sales_review: Vec<UnresolvedSale>,
    purchases_review: Vec<UnresolvedPurchase>,
}

impl Preparation {
    pub(in crate::models) async fn new(
        connection: &mut impl Connection,
        declaration: &Declaration,
        filing_date: Option<Date>,
    ) -> Result<Self, Error> {
        let period = declaration.period;
        let settings = connection.singleton::<BusinessSettings>().fetch().await?;
        let sales = Ca3Sales::prepare(connection, period).await?;
        let purchases = Ca3Purchases::prepare(connection, declaration, filing_date, settings.vat_liability).await?;
        let mut warnings = Vec::new();

        let previous_month = period
            .previous_day()
            .and_then(|date| date.replace_day(1).ok())
            .ok_or_else(|| Error::InvalidValue("invalid declaration month".into()))?;

        let previous = connection
            .repository::<Declaration>()
            .find(Some(previous_month))
            .await?
            .iter()
            .find(|record| record.authority == Authority::Tva)
            .and_then(Ca3Filing::filed);

        let vat_start = match settings.vat_liability {
            Some(VatLiability::From(start)) => Some(start),
            _ => None,
        };

        let credit = Ca3Filing::carry_into(period, filing_date, vat_start, previous.as_ref());

        let available_credit = match credit {
            Ok(value) => Some(Price::from_euros(value.normalize())),
            Err(issue) => {
                warnings.push(issue);
                None
            }
        };

        if !sales.review.is_empty() {
            warnings.push(Ca3Warning::UnresolvedSales);
        }

        if !purchases.review.is_empty() {
            warnings.push(Ca3Warning::UnresolvedPurchases);
        }

        let balance = match (&sales.vat_due, &purchases.deductible_vat, available_credit) {
            (Some(due), Some(deductible), Some(credit)) if warnings.is_empty() => {
                Some(&(due - deductible) - &WidePrice::from(credit))
            }
            _ => None,
        };

        Ok(Self {
            calculation: Calculation {
                vat_start,
                vat_exempt: settings.vat_liability == Some(VatLiability::Exempt),
                sales: sales.fields,
                purchases: purchases.fields,
                sale_inputs: sales.inputs,
                unresolved_sales: sales.review.iter().map(|sale| sale.source).collect(),
                unresolved_purchases: purchases.review.iter().map(|purchase| purchase.entry_id).collect(),
                previous,
                estimate: Ca3Estimate {
                    vat_due: sales.vat_due,
                    deductible_vat: purchases.deductible_vat,
                    available_credit,
                    balance,
                },
                warnings,
            },
            sales_review: sales.review,
            purchases_review: purchases.review,
        })
    }

    pub(in crate::models) fn deductions(&self) -> Option<&[Ca3PurchaseField]> {
        self.calculation
            .estimate
            .deductible_vat
            .as_ref()
            .map(|_| self.calculation.purchases.as_slice())
    }
}

#[derive(Debug)]
#[cfg_attr(feature = "serde", derive(Serialize), serde(rename_all = "UPPERCASE"))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub enum Ca3Unit {
    Ht,
    Vat,
}

#[derive(Debug)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub enum Ca3CreditBox {
    #[cfg_attr(feature = "serde", serde(rename = "22"))]
    CarryForward,
}

/// One copyable company amount in whole euros. Sales show HT and deductions and credit show VAT.
#[derive(Debug)]
#[cfg_attr(
    feature = "serde",
    derive(Serialize),
    serde(tag = "source", rename_all = "snake_case")
)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub enum Ca3Field {
    Sales {
        label: &'static str,
        unit: Ca3Unit,
        #[cfg_attr(feature = "serde", serde(flatten))]
        detail: Ca3SalesField,
    },
    Purchases {
        label: &'static str,
        unit: Ca3Unit,
        #[cfg_attr(feature = "serde", serde(flatten))]
        detail: Ca3PurchaseField,
    },
    Credit {
        field: Ca3CreditBox,
        label: &'static str,
        unit: Ca3Unit,
        amount: Price,
        declaration_id: DeclarationId,
    },
}

/// Proposed amounts and their supporting inputs. Submitted amounts belong to the declaration.
#[derive(Debug)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct Ca3Calculation {
    pub vat_liability: Option<VatLiability>,
    pub fields: Vec<Ca3Field>,
    pub sale_inputs: Vec<Ca3SaleInput>,
    pub unresolved_sales: Vec<SaleSource>,
    pub unresolved_purchase_entries: Vec<i64>,
    pub previous: Option<Ca3Filing>,
    pub estimate: Ca3Estimate,
    pub warnings: Vec<Ca3Warning>,
}

impl From<Calculation> for Ca3Calculation {
    fn from(value: Calculation) -> Self {
        let sales = value.sales.into_iter().map(|detail| Ca3Field::Sales {
            label: match detail.field {
                Ca3SalesBox::A1 => "Ventes, prestations de services",
                Ca3SalesBox::StandardRate => "Taux normal 20 %",
                Ca3SalesBox::E2 => "Autres opérations non imposables",
                Ca3SalesBox::F2 => "Livraisons intracommunautaires B to B",
            },
            unit: Ca3Unit::Ht,
            detail,
        });

        let purchases = value.purchases.into_iter().map(|detail| Ca3Field::Purchases {
            label: match detail.field {
                Ca3PurchaseBox::Equipment => "Biens constituant des immobilisations",
                Ca3PurchaseBox::Other => "Autres biens et services",
                Ca3PurchaseBox::Omission => "Autre TVA à déduire",
            },
            unit: Ca3Unit::Vat,
            detail,
        });

        let credit = value
            .previous
            .as_ref()
            .zip(value.estimate.available_credit)
            .filter(|(_, amount)| *amount > Price::from_euros(0))
            .map(|(prior, amount)| Ca3Field::Credit {
                field: Ca3CreditBox::CarryForward,
                label: "Report du crédit de TVA",
                unit: Ca3Unit::Vat,
                amount,
                declaration_id: prior.id,
            });

        Self {
            vat_liability: if value.vat_exempt {
                Some(VatLiability::Exempt)
            } else {
                value.vat_start.map(VatLiability::From)
            },
            fields: sales.chain(purchases).chain(credit).collect(),
            sale_inputs: value.sale_inputs,
            unresolved_sales: value.unresolved_sales,
            unresolved_purchase_entries: value.unresolved_purchases,
            previous: value.previous,
            estimate: value.estimate,
            warnings: value.warnings,
        }
    }
}

#[derive(Debug)]
#[cfg_attr(feature = "serde", derive(Serialize), serde(rename_all = "snake_case"))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub enum Ca3FilingWarning {
    MissingCalculation,
    UnconfirmedCreditUse,
    UncertainAllocation,
}

impl Ca3FilingWarning {
    fn review(declaration: &DeclarationRecord, filed: Option<&Calculation>) -> Vec<Self> {
        let Some(submitted) = Ca3Filing::filed(declaration) else {
            return Vec::new();
        };

        let mut warnings = Vec::new();

        if submitted.available().is_none() {
            warnings.push(Self::UncertainAllocation);
        }

        if let Some(calculation) = filed {
            let used = submitted.used.unwrap_or_else(|| Price::from_euros(0));

            if calculation.estimate.available_credit != Some(used) {
                warnings.push(Self::UnconfirmedCreditUse);
            }
        } else {
            warnings.push(Self::MissingCalculation);
        }

        warnings
    }
}

/// A monthly return with current review items. A filed return without a saved
/// calculation has no comparison. Settlement follows the declaration alone.
#[derive(Debug)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct Ca3 {
    pub declaration: DeclarationRecord,
    pub current: Ca3Calculation,
    pub sales_review: Vec<UnresolvedSale>,
    pub purchases_review: Vec<UnresolvedPurchase>,
    pub filed: Option<Ca3Calculation>,
    pub sources_changed: Option<bool>,
    /// Submitted credit figures that cannot be reconciled with the filing.
    pub filing_warnings: Vec<Ca3FilingWarning>,
}

impl<C: Connection> Handle<'_, C, Declaration, AsRepository> {
    /// Prepares the monthly CA3 alongside the filed amounts and supporting lines.
    /// Fails with [Error::NotFound] for a missing return or another authority.
    pub async fn ca3(mut self, id: DeclarationId) -> Result<Ca3, Error> {
        let mut transaction = self.begin_with(IsolationLevel::RepeatableRead).await?;
        let declaration = transaction.repository::<Declaration>().fetch_by_id(id).await?;

        if declaration.authority != Authority::Tva {
            return Err(Error::NotFound);
        }

        let current = Preparation::new(&mut transaction, &declaration, declaration.filing_date).await?;

        let (filed, sources_changed): (Option<Calculation>, Option<bool>) =
            sqlx::query_as("SELECT ca3, ca3 <> $2 FROM monthly_returns WHERE id = $1")
                .bind(id)
                .bind(&current.calculation)
                .fetch_one(transaction.executor())
                .await?;

        transaction.commit().await?;

        Ok(Ca3 {
            filing_warnings: Ca3FilingWarning::review(&declaration, filed.as_ref()),
            declaration,
            current: current.calculation.into(),
            sales_review: current.sales_review,
            purchases_review: current.purchases_review,
            filed: filed.map(Into::into),
            sources_changed,
        })
    }
}
