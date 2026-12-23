use acebau_unit::Decimal;
use time::{Date, Month};

use crate::{
    invoice::{Breakdown, FrenchNumber, Invoice, InvoiceFormat, Line, Source},
    pdf::{Cell, Layout, Pdf},
};

type Row<'a> = &'a [Cell];

/// Single-page French Shopify VAT invoices with separate shipping charges.
pub struct ShopifyFormat;

struct Header<'a>(&'a [Row<'a>]);

struct Vat {
    rate: Decimal,
    amount: Decimal,
}

trait RowExt {
    /// Amount on a two-column summary row with this heading.
    fn amount(&self, label: &str) -> Option<Decimal>;

    /// VAT rate and tax amount on a three-column summary row.
    fn tax(&self, label: &str) -> Option<Vat>;
}

trait StrExt {
    /// Invoice text with punctuation as printed.
    fn printed_text(&self) -> String;

    /// A calendar date with the French month written in full.
    fn date(&self) -> Option<Date>;

    /// VAT as a fraction of the taxable amount.
    fn vat_rate(&self) -> Option<Decimal>;
}

impl InvoiceFormat for ShopifyFormat {
    type Document = Pdf;

    fn parse(pdf: &Pdf) -> Option<Invoice> {
        let mut pages = pdf.pages(Layout::Horizontal);

        if pages.len() != 1 {
            return None;
        }

        let page = pages.next()?.ok()?;
        let rows = page.lines().map(|(_, row)| row).collect::<Vec<_>>();
        let headings = ["Description", "Quantité", "Prix unitaire", "Taux de TVA", "Montant"];

        let table = rows
            .iter()
            .position(|row| row.iter().map(|cell| cell.1.as_str()).eq(headings))?;

        let (header, body) = rows.split_at(table);
        let header = Header(header);
        let reference = header.value("Numéro de facture")?.printed_text();
        let number = reference.strip_prefix("INV-FR-")?;
        let reference = (!number.is_empty() && number.bytes().all(|b| b.is_ascii_digit())).then_some(reference);
        let (columns, body) = body.split_first()?;
        let mut items = body.iter().copied().peekable();
        let mut lines = Vec::new();

        while let Some([description, quantity, price, rate, amount]) = items.peek().copied() {
            items.next();

            let discount = match items.next_if(|row| matches!(row, [Cell(x, _)] if *x > columns[3].0)) {
                Some([Cell(_, value)]) => Some(value.printed_text().money().filter(|v| *v < Decimal::ZERO)?),
                _ => None,
            };

            lines.push(Line {
                sku: None,
                description: description.1.printed_text(),
                quantity: quantity.1.number(0..=0)?,
                unit_price: price.1.money()?,
                vat_rate: rate.1.vat_rate()?,
                total: amount.1.money()?,
                discount,
            });
        }

        if lines.is_empty() {
            return None;
        }

        let subtotal = items.next()?.amount("Sous-total")?;
        let merchandise_vat = items.next()?.tax("TVA")?;
        let shipping_net = items.next()?.amount("Expédition")?;
        let shipping_vat = items.next()?.tax("Expédition TVA")?;
        let total = items.next()?.amount("Total")?;

        if items.flatten().any(|cell| cell.1.ends_with('€')) {
            return None;
        }

        Some(Invoice {
            source: Source::Shopify,
            reference,
            issued: header.value("Date d'émission").and_then(StrExt::date),
            supplied: header.value("Date de fourniture").and_then(StrExt::date),
            customer: header.customer(),
            due: None,
            lines,
            discount: None,
            subtotal,
            net: subtotal.checked_add(shipping_net)?,
            vat: merchandise_vat.amount.checked_add(shipping_vat.amount)?,
            breakdown: Some(Box::new(Breakdown::Additional {
                header_total: Some(header.value("Total de la facture")?.money()?),
                merchandise_vat: merchandise_vat.amount,
                merchandise_vat_rate: Some(merchandise_vat.rate),
                shipping_net,
                shipping_vat_rate: Some(shipping_vat.rate),
                shipping_vat: shipping_vat.amount,
            })),
            total,
        })
    }
}

impl Header<'_> {
    fn customer(&self) -> Option<String> {
        self.value("Facturer à")
            .filter(|name| !name.starts_with(char::is_numeric))
            .map(StrExt::printed_text)
    }

    /// The value below a unique heading. Only the invoice total is right aligned.
    fn value(&self, label: &str) -> Option<&str> {
        let mut labels = self.0.iter().enumerate().flat_map(|(i, row)| {
            row.iter()
                .filter(move |cell| cell.1 == label || (label == "Date d'émission" && cell.1 == "Date d’émission"))
                .map(move |cell| (i, cell.0))
        });

        let (index, column) = labels.next()?;

        if labels.next().is_some() {
            return None;
        }

        let mut rows = self.0[index + 1..].iter();
        let row = rows.find(|row| !matches!(row, [Cell(_, title)] if title == "FACTURE"))?;

        if label == "Total de la facture" {
            return match row {
                [_, Cell(_, amount)] => Some(amount),
                _ => None,
            };
        }

        let mut values = row.iter().filter(|cell| cell.0 == column);
        let value = values.next()?;

        values.next().is_none().then_some(value.1.as_str())
    }
}

impl RowExt for Row<'_> {
    fn amount(&self, label: &str) -> Option<Decimal> {
        match self {
            [Cell(_, title), Cell(_, value)] if title == label => value.money(),
            _ => None,
        }
    }

    fn tax(&self, label: &str) -> Option<Vat> {
        match self {
            [Cell(_, title), Cell(_, rate), Cell(_, value)] if title == label => Some(Vat {
                rate: rate.vat_rate()?,
                amount: value.money()?,
            }),
            _ => None,
        }
    }
}

impl StrExt for str {
    fn printed_text(&self) -> String {
        self.replace('\u{e088}', "-")
            .replace('\u{e081}', "(")
            .replace('\u{e082}', ")")
    }

    fn date(&self) -> Option<Date> {
        let mut parts = self.split_whitespace();
        let day = parts.next()?;

        if !day.bytes().all(|b| b.is_ascii_digit()) || day.len() > 2 {
            return None;
        }

        let month = match parts.next()? {
            "janvier" => Month::January,
            "février" => Month::February,
            "mars" => Month::March,
            "avril" => Month::April,
            "mai" => Month::May,
            "juin" => Month::June,
            "juillet" => Month::July,
            "août" => Month::August,
            "septembre" => Month::September,
            "octobre" => Month::October,
            "novembre" => Month::November,
            "décembre" => Month::December,
            _ => return None,
        };

        let year = parts.next()?;

        if year.len() != 4 || !year.bytes().all(|b| b.is_ascii_digit()) || parts.next().is_some() {
            return None;
        }

        Date::from_calendar_date(year.parse().ok()?, month, day.parse().ok()?).ok()
    }

    fn vat_rate(&self) -> Option<Decimal> {
        let printed = self.printed_text();
        let rate = printed
            .strip_prefix('(')
            .and_then(|s| s.strip_suffix(')'))
            .unwrap_or(&printed);
        let rate = rate.strip_suffix('%')?.trim_end().number(0..=2)?;

        (Decimal::ZERO..=Decimal::ONE_HUNDRED)
            .contains(&rate)
            .then(|| rate / Decimal::ONE_HUNDRED)
    }
}

#[cfg(test)]
mod tests {
    use acebau_unit::Decimal;

    use super::{Header, StrExt};
    use crate::pdf::Cell;

    #[test]
    fn reads_hyphenated_billing_name() {
        let heading = [Cell(10, "Facturer à".into())];
        let name = [Cell(10, "Client\u{e088}Test".into())];

        assert_eq!(Header(&[&heading, &name]).customer().as_deref(), Some("Client-Test"));
    }

    #[test]
    fn reads_shopify_font_punctuation() {
        assert_eq!("INV\u{e088}FR\u{e088}902".printed_text(), "INV-FR-902");
        assert_eq!("\u{e081}5,5 %\u{e082}".vat_rate(), Some(Decimal::new(55, 3)));
        assert_eq!("\u{e088}2,00 €".printed_text(), "-2,00 €");
    }
}
