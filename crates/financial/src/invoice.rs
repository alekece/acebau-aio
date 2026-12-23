//! Local previews of issued invoices.

mod ankorstore;
mod indy;
mod shopify;

use std::ops::RangeInclusive;

use acebau_unit::Decimal;
pub use ankorstore::AnkorstoreFormat;
pub use indy::IndyFormat;
pub use shopify::ShopifyFormat;
use time::Date;

use crate::pdf::{Pdf, PdfOptions};

/// The application that issued the invoice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema), schema(as = InvoiceSource))]
pub enum Source {
    Indy,
    Shopify,
    Ankorstore,
}

/// Printed values for review, in euros. Missing details need manual entry.
/// Neither an issue date nor a due date indicates a collection.
#[derive(Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema), schema(as = PrintedInvoice))]
pub struct Invoice {
    pub source: Source,
    pub reference: Option<String>,
    pub customer: Option<String>,
    pub issued: Option<Date>,
    pub due: Option<Date>,
    /// Date of supply, when stated separately.
    #[cfg_attr(feature = "serde", serde(skip_serializing_if = "Option::is_none"))]
    pub supplied: Option<Date>,
    pub lines: Vec<Line>,
    /// Printed subtotal excluding VAT, after line discounts and before any invoice-level discount.
    #[cfg_attr(feature = "utoipa", schema(value_type = String))]
    pub subtotal: Decimal,
    /// Signed adjustment excluding VAT, when printed.
    #[cfg_attr(feature = "utoipa", schema(value_type = Option<String>))]
    pub discount: Option<Decimal>,
    /// Invoice amount after discounts, including shipping and excluding VAT.
    #[cfg_attr(feature = "utoipa", schema(value_type = String))]
    pub net: Decimal,
    #[cfg_attr(feature = "utoipa", schema(value_type = String))]
    pub vat: Decimal,
    /// Printed VAT and shipping details, when itemized.
    #[cfg_attr(feature = "serde", serde(skip_serializing_if = "Option::is_none"))]
    pub breakdown: Option<Box<Breakdown>>,
    /// Total including VAT.
    #[cfg_attr(feature = "utoipa", schema(value_type = String))]
    pub total: Decimal,
}

/// How the invoice accounts for shipping and VAT.
#[derive(Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize), serde(untagged))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema), schema(as = InvoiceBreakdown))]
pub enum Breakdown {
    /// Shipping is added to the printed subtotal.
    Additional {
        /// Grand total repeated at the top of the invoice.
        #[cfg_attr(feature = "serde", serde(skip_serializing_if = "Option::is_none"))]
        #[cfg_attr(feature = "utoipa", schema(value_type = Option<String>))]
        header_total: Option<Decimal>,
        #[cfg_attr(feature = "utoipa", schema(value_type = String))]
        merchandise_vat: Decimal,
        #[cfg_attr(feature = "serde", serde(skip_serializing_if = "Option::is_none"))]
        #[cfg_attr(feature = "utoipa", schema(value_type = Option<String>))]
        merchandise_vat_rate: Option<Decimal>,
        #[cfg_attr(feature = "utoipa", schema(value_type = String))]
        shipping_net: Decimal,
        #[cfg_attr(feature = "utoipa", schema(value_type = String))]
        shipping_vat: Decimal,
        #[cfg_attr(feature = "serde", serde(skip_serializing_if = "Option::is_none"))]
        #[cfg_attr(feature = "utoipa", schema(value_type = Option<String>))]
        shipping_vat_rate: Option<Decimal>,
    },
    /// The subtotal and VAT already include any shipping charges.
    Included {
        #[cfg_attr(feature = "utoipa", schema(value_type = String))]
        merchandise_vat: Decimal,
        #[cfg_attr(feature = "utoipa", schema(value_type = String))]
        merchandise_vat_rate: Decimal,
        #[cfg_attr(feature = "utoipa", schema(required = true))]
        included_shipping: Option<Shipping>,
    },
}

/// Shipping charges already included in the printed totals.
#[derive(Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema), schema(as = InvoiceShipping))]
pub struct Shipping {
    #[cfg_attr(feature = "utoipa", schema(value_type = String))]
    pub net: Decimal,
    #[cfg_attr(feature = "utoipa", schema(value_type = String))]
    pub vat: Decimal,
    #[cfg_attr(feature = "utoipa", schema(value_type = String))]
    pub vat_rate: Decimal,
}

/// One printed line before any invoice-level discount, excluding VAT.
#[derive(Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema), schema(as = PrintedInvoiceLine))]
pub struct Line {
    pub description: String,
    /// The SKU as printed, when present.
    #[cfg_attr(feature = "serde", serde(skip_serializing_if = "Option::is_none"))]
    pub sku: Option<String>,
    #[cfg_attr(feature = "utoipa", schema(value_type = String))]
    pub quantity: Decimal,
    #[cfg_attr(feature = "utoipa", schema(value_type = String))]
    pub unit_price: Decimal,
    /// Share of the taxable amount, e.g. 0.2 for 20 %.
    #[cfg_attr(feature = "utoipa", schema(value_type = String))]
    pub vat_rate: Decimal,
    /// Signed adjustment to the printed line total, excluding VAT.
    #[cfg_attr(feature = "serde", serde(skip_serializing_if = "Option::is_none"))]
    #[cfg_attr(feature = "utoipa", schema(value_type = Option<String>))]
    pub discount: Option<Decimal>,
    #[cfg_attr(feature = "utoipa", schema(value_type = String))]
    pub total: Decimal,
}

/// A format for reading one issued invoice.
pub trait InvoiceFormat {
    /// The document from which the invoice is read.
    type Document;

    /// Returns the printed values for review, or None when the invoice requires manual entry.
    /// Missing details and discrepancies in [Invoice::totals_agree] need review before confirmation.
    fn parse(document: &Self::Document) -> Option<Invoice>;
}

trait FrenchNumber {
    /// A decimal with the expected number of fractional digits.
    fn number(&self, places: RangeInclusive<usize>) -> Option<Decimal>;

    /// An amount in euros with two decimal places.
    fn money(&self) -> Option<Decimal>;
}

impl Invoice {
    /// PDF limits for invoices, which may use many embedded font subsets.
    pub fn pdf_options() -> PdfOptions {
        PdfOptions {
            max_page_fonts: 24,
            ..PdfOptions::default()
        }
    }

    /// Reads the printed details of a supported invoice, or returns None when it needs manual entry.
    pub fn from_pdf(pdf: &Pdf) -> Option<Self> {
        IndyFormat::parse(pdf)
            .or_else(|| ShopifyFormat::parse(pdf))
            .or_else(|| AnkorstoreFormat::parse(pdf))
    }

    /// Whether the printed line totals, discount, net, VAT and grand total add up.
    pub fn totals_agree(&self) -> bool {
        let mut subtotal = self.lines.iter().try_fold(Decimal::ZERO, |sum, line| {
            sum.checked_add(line.total)?
                .checked_add(line.discount.unwrap_or_default())
        });

        let mut net = self.subtotal.checked_add(self.discount.unwrap_or_default());

        let breakdown_agrees = match self.breakdown.as_deref() {
            Some(Breakdown::Additional {
                header_total,
                merchandise_vat,
                shipping_net,
                shipping_vat,
                ..
            }) => {
                net = net.and_then(|amount| amount.checked_add(*shipping_net));

                header_total.is_none_or(|amount| amount == self.total)
                    && merchandise_vat.checked_add(*shipping_vat) == Some(self.vat)
            }
            Some(Breakdown::Included {
                merchandise_vat,
                included_shipping,
                ..
            }) => {
                let shipping = included_shipping.as_ref();

                subtotal = subtotal.and_then(|amount| amount.checked_add(shipping.map_or(Decimal::ZERO, |s| s.net)));

                merchandise_vat.checked_add(shipping.map_or(Decimal::ZERO, |s| s.vat)) == Some(self.vat)
            }
            None => true,
        };

        subtotal == Some(self.subtotal)
            && net == Some(self.net)
            && breakdown_agrees
            && self.net.checked_add(self.vat) == Some(self.total)
    }
}

impl FrenchNumber for str {
    fn number(&self, places: RangeInclusive<usize>) -> Option<Decimal> {
        let unsigned = self.strip_prefix('-').unwrap_or(self);
        let (whole, fraction) = unsigned.split_once(',').unwrap_or((unsigned, ""));

        if whole.is_empty()
            || self.ends_with(',')
            || !places.contains(&fraction.len())
            || !fraction.bytes().all(|b| b.is_ascii_digit())
        {
            return None;
        }

        let mut groups = whole.split([' ', '\u{a0}', '\u{202f}']);
        let first = groups.next()?;

        if first.is_empty()
            || whole.bytes().filter(u8::is_ascii_digit).count() > 15
            || !first.bytes().all(|b| b.is_ascii_digit())
            || (first.len() > 3 && groups.clone().next().is_some())
            || !groups.all(|group| group.len() == 3 && group.bytes().all(|b| b.is_ascii_digit()))
        {
            return None;
        }

        let digits = self.replace([' ', '\u{a0}', '\u{202f}'], "");

        Decimal::from_str_exact(&digits.replace(',', ".")).ok()
    }

    fn money(&self) -> Option<Decimal> {
        self.strip_suffix('€')?.trim_end().number(2..=2)
    }
}
