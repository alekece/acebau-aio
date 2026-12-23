use acebau_unit::Decimal;
use time::{Date, macros::format_description};

use crate::{
    invoice::{Breakdown, FrenchNumber, Invoice, InvoiceFormat, Line, Shipping, Source},
    pdf::{Cell, Layout, Pdf},
};

type Row<'a> = &'a [Cell];

const SHIPPING: &str = "Frais de livraison (HT)";

/// French Ankorstore sales invoices with one page of items and an optional page of terms.
pub struct AnkorstoreFormat;

struct Header<'a>(&'a [Row<'a>]);

struct Summary {
    subtotal: Decimal,
    net: Decimal,
    vat: Decimal,
    total: Decimal,
    breakdown: Option<Box<Breakdown>>,
}

trait RowExt {
    fn has_labels(&self, labels: &[&str]) -> bool;
    fn amount(&self, label: &str) -> Option<Decimal>;
}

trait StrExt {
    fn valid_reference(&self) -> bool;
    fn vat_rate(&self) -> Option<Decimal>;
}

impl InvoiceFormat for AnkorstoreFormat {
    type Document = Pdf;

    fn parse(pdf: &Pdf) -> Option<Invoice> {
        let pages = pdf.pages(Layout::Offset);

        if pages.len() > 2 {
            return None;
        }

        let pages = pages.collect::<Result<Vec<_>, _>>().ok()?;

        let (first, rest) = pages.split_first()?;
        let rows = first.lines().map(|(_, row)| row).collect::<Vec<_>>();
        let columns = ["Description", "Prix unitaire HT", "Quantité", "Total HT"];

        let table = rows
            .iter()
            .position(|row| row.has_labels(&columns) || row.has_labels(&columns[1..]))?;

        let (header, body) = rows.split_at(table);
        let header = Header(header);

        header.value("Facture émise au nom et pour le compte de :")?;

        let reference = header.value("N° de facture : ")?;
        let series = reference.strip_prefix("FR")?;
        let reference = series.valid_reference().then(|| reference.to_owned());

        let (headings, body) = body.split_first()?;

        // In the older layout the description heading sits one point below the numeric headings.
        let body = if headings.len() == 3 {
            let (description, body) = body.split_first()?;

            description.has_labels(&["Description"]).then_some(body)?
        } else {
            body
        };

        let mut lines = Vec::new();
        let mut items = body;

        while let Some((line, remaining)) = Line::ankorstore(items) {
            lines.push(line);
            items = remaining;
        }

        if lines.is_empty() {
            return None;
        }

        let end = items
            .iter()
            .position(|row| matches!(row, [Cell(_, label), _] if label == "Montant total TTC"))?;

        let (amounts, footer) = items.split_at(end + 1);
        let summary = Summary::parse(amounts)?;

        let mut issuer = false;

        for row in footer
            .iter()
            .copied()
            .chain(rest.iter().flat_map(|page| page.lines().map(|(_, row)| row)))
        {
            for Cell(_, text) in row {
                if text.ends_with('€') || text == "Description" {
                    return None;
                }

                issuer |= text.starts_with("Facture éditée par Ankorstore,");
            }
        }

        if !issuer {
            return None;
        }

        Some(Invoice {
            source: Source::Ankorstore,
            reference,
            customer: header.customer(),
            issued: header.date("Date de facture : "),
            due: header.date("Date d'échéance : "),
            supplied: None,
            lines,
            discount: None,
            subtotal: summary.subtotal,
            net: summary.net,
            vat: summary.vat,
            total: summary.total,
            breakdown: summary.breakdown,
        })
    }
}

impl Header<'_> {
    fn value(&self, label: &str) -> Option<&str> {
        let mut values = self
            .0
            .iter()
            .copied()
            .flatten()
            .filter_map(|cell| cell.1.strip_prefix(label));

        let value = values.next()?;

        values.next().is_none().then_some(value)
    }

    fn customer(&self) -> Option<String> {
        let mut rows = self.0.windows(2).filter_map(|pair| match pair[0] {
            [_, Cell(column, label)] if label == "Adresse de facturation :" => Some((*column, pair[1])),
            _ => None,
        });

        let (column, row) = rows.next()?;
        let mut names = row.iter().filter(|cell| cell.0 >= column);
        let Cell(_, name) = names.next()?;

        (rows.next().is_none() && names.next().is_none() && !name.starts_with(char::is_numeric)).then(|| name.clone())
    }

    fn date(&self, label: &str) -> Option<Date> {
        Date::parse(self.value(label)?, format_description!("[day]/[month]/[year]")).ok()
    }
}

impl Line {
    fn ankorstore<'a>(rows: &'a [Row<'a>]) -> Option<(Self, &'a [Row<'a>])> {
        let [title, [origin], stock, [tax], rest @ ..] = rows else {
            return None;
        };

        let (description, sku, prices, remaining) = match (*title, *stock, rest) {
            ([description], [sku, prices @ ..], [[code], remaining @ ..]) if code.1.starts_with("HS Code: ") => {
                (description, sku, prices, remaining)
            }
            ([description, prices @ ..], [sku], remaining) => (description, sku, prices, remaining),
            _ => return None,
        };

        let [price, quantity, total] = prices else {
            return None;
        };

        if !origin.1.starts_with("Origine: ") {
            return None;
        }

        let line = Self {
            description: description.1.clone(),
            sku: Some(sku.1.strip_prefix("SKU: ")?.to_owned()),
            quantity: quantity.1.number(0..=0)?,
            unit_price: price.1.money()?,
            vat_rate: tax.1.strip_prefix("TVA: ")?.vat_rate()?,
            total: total.1.money()?,
            discount: None,
        };

        Some((line, remaining))
    }
}

impl Summary {
    fn parse(rows: &[Row<'_>]) -> Option<Self> {
        let (shipping, rows) = match rows {
            [row @ [Cell(_, label), _], rest @ ..] if label == SHIPPING => (Some(row.amount(SHIPPING)?), rest),
            _ => (None, rows),
        };

        let [net, tax, details @ .., total] = rows else {
            return None;
        };

        let subtotal = net.amount("Montant total HT")?;
        let vat = tax.amount("Montant total TVA")?;
        let mut summary = Self {
            subtotal,
            net: subtotal,
            vat,
            total: total.amount("Montant total TTC")?,
            breakdown: None,
        };

        summary.breakdown = match details {
            [] if shipping.is_none() => None,
            [net, tax] if shipping.is_none() => {
                let shipping_net = net.amount(SHIPPING)?;
                let shipping_vat = tax.amount("TVA sur les frais de livraison")?;

                summary.net = subtotal.checked_add(shipping_net)?;
                summary.vat = vat.checked_add(shipping_vat)?;

                Some(Box::new(Breakdown::Additional {
                    header_total: None,
                    merchandise_vat: vat,
                    merchandise_vat_rate: None,
                    shipping_net,
                    shipping_vat,
                    shipping_vat_rate: None,
                }))
            }
            [[label, amount], details @ ..] => {
                let included_shipping = match (shipping, details) {
                    (None, []) => None,
                    (Some(net), [[tax, charge]]) => Some(Shipping {
                        net,
                        vat_rate: tax
                            .1
                            .strip_prefix("Dont TVA sur frais de livraison (")?
                            .strip_suffix(')')?
                            .vat_rate()?,
                        vat: charge.1.money()?,
                    }),
                    _ => return None,
                };

                Some(Box::new(Breakdown::Included {
                    merchandise_vat_rate: label.1.strip_prefix("Dont TVA à ")?.vat_rate()?,
                    merchandise_vat: amount.1.money()?,
                    included_shipping,
                }))
            }
            _ => return None,
        };

        Some(summary)
    }
}

impl RowExt for Row<'_> {
    fn has_labels(&self, labels: &[&str]) -> bool {
        self.iter().map(|cell| cell.1.as_str()).eq(labels.iter().copied())
    }

    fn amount(&self, label: &str) -> Option<Decimal> {
        match self {
            [title, amount] if title.1 == label => amount.1.money(),
            _ => None,
        }
    }
}

impl StrExt for str {
    fn valid_reference(&self) -> bool {
        self.split_once('-').is_some_and(|(series, number)| {
            series.len() == 6
                && series.bytes().take(4).all(|b| b.is_ascii_digit())
                && series.bytes().skip(4).all(|b| b.is_ascii_uppercase())
                && !number.is_empty()
                && number.bytes().all(|b| b.is_ascii_digit())
        })
    }

    fn vat_rate(&self) -> Option<Decimal> {
        let rate = self.strip_suffix('%')?.number(0..=2)?;

        (Decimal::ZERO..=Decimal::ONE_HUNDRED)
            .contains(&rate)
            .then(|| rate / Decimal::ONE_HUNDRED)
    }
}
