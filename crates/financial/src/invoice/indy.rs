use std::ops::RangeInclusive;

use acebau_unit::Decimal;
use time::{Date, macros::format_description};

use crate::{
    invoice::{Invoice, InvoiceFormat, Line, Source},
    pdf::{Cell, Layout, Pdf},
};

type Row<'a> = &'a [Cell];

/// Indy invoices with one page of items and totals on that page or the next.
pub struct IndyFormat;

/// The header, line items and totals of one Indy invoice.
struct Indy<'a> {
    header: &'a [Row<'a>],
    columns: Row<'a>,
    items: &'a [Row<'a>],
    summary: &'a [Row<'a>],
}

trait RowExt {
    /// Whether this row introduces the totals before any discount.
    fn starts_summary(&self) -> bool;

    /// The item and its printed amounts, if every column is readable.
    fn line(&self) -> Option<Line>;
}

trait StrExt {
    /// Whether the words match, regardless of spacing.
    fn matches_label(&self, expected: &str) -> bool;

    /// A calendar date written as day, month and year.
    fn date(&self) -> Option<Date>;

    /// A decimal with the expected number of fractional digits.
    fn number(&self, places: RangeInclusive<usize>) -> Option<Decimal>;

    /// An amount in euros with two decimal places.
    fn money(&self) -> Option<Decimal>;
}

impl InvoiceFormat for IndyFormat {
    type Document = Pdf;

    fn parse(pdf: &Pdf) -> Option<Invoice> {
        if !pdf
            .applications()
            .any(|name| matches!(name.as_str(), "Indy" | "indy.fr" | "app.indy.fr"))
        {
            return None;
        }

        let pages = pdf.pages(Layout::Horizontal);

        if pages.len() > 2 {
            return None;
        }

        let pages = pages.collect::<Result<Vec<_>, _>>().ok()?;

        // The repeated payment information starts at the page origin.
        let rows = pages
            .iter()
            .map(|page| {
                page.lines()
                    .map(|(_, cells)| cells)
                    .skip_while(|cells| cells[0].0 == 0)
                    .collect::<Vec<_>>()
            })
            .collect::<Vec<_>>();

        let (first, rest) = rows.split_first()?;
        let headings = ["Libellé", "Quantité", "Prix unitaire HT", "TVA", "Total HT"];

        let table = first
            .iter()
            .position(|row| row.iter().map(|cell| cell.1.as_str()).eq(headings))?;

        let (header, body) = first.split_at(table);
        let (columns, body) = body.split_first()?;

        let (items, summary) = match rest {
            [] => body.split_at(body.iter().position(RowExt::starts_summary)?),
            [second] if second.first().is_some_and(RowExt::starts_summary) => (body, second.as_slice()),
            _ => return None,
        };

        if items.is_empty() {
            return None;
        }

        Indy {
            header,
            columns,
            items,
            summary,
        }
        .invoice()
    }
}

impl Indy<'_> {
    fn customer(&self) -> Option<String> {
        match self.header.first()? {
            [Cell(left, _), Cell(right, name)] if *left < self.columns[1].0 && *right > self.columns[2].0 => {
                Some(name.clone())
            }
            _ => None,
        }
    }

    fn header_value(&self, label: &str) -> Option<&str> {
        let mut values = self.header.iter().filter_map(|row| match row {
            [Cell(_, text)] => text.strip_prefix(label),
            _ => None,
        });

        let value = values.next()?;

        values.next().is_none().then_some(value)
    }

    fn reference(&self) -> Option<String> {
        let reference = self.header_value("Facture ")?;
        let number = reference.strip_prefix("F-")?;

        number
            .split('-')
            .all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()))
            .then(|| reference.to_owned())
    }

    fn due(&self) -> Option<Date> {
        match self.summary {
            [[Cell(_, title), ..], [Cell(_, date), ..], ..] if title.matches_label("Échéance de paiement") => {
                date.date()
            }
            _ => None,
        }
    }

    fn invoice(&self) -> Option<Invoice> {
        let lines = self.items.iter().map(RowExt::line).collect::<Option<Vec<_>>>()?;

        let mut amounts = self
            .summary
            .iter()
            .filter_map(|row| match row {
                [.., Cell(_, label), Cell(_, amount)]
                    if amount.ends_with('€')
                        || matches!(label.split_whitespace().next(), Some("Total" | "Remise" | "TVA")) =>
                {
                    Some((label.as_str(), amount))
                }
                _ => None,
            })
            .peekable();

        let subtotal = amounts
            .next_if(|(label, _)| label.matches_label("Total HT"))?
            .1
            .money()?;

        let discount = amounts.next_if(|(label, _)| label.split_whitespace().next() == Some("Remise"));

        let (discount, net) = if let Some((_, amount)) = discount {
            let discount = amount.money().filter(|value| *value < Decimal::ZERO)?;

            let net = amounts
                .next_if(|(label, _)| label.matches_label("Total HT final"))?
                .1
                .money()?;

            (Some(discount), net)
        } else {
            (None, subtotal)
        };

        let vat = amounts.next_if(|(label, _)| *label == "TVA")?.1;
        let total = amounts.next_if(|(label, _)| label.matches_label("Total TTC"))?.1;

        if amounts.next().is_some() {
            return None;
        }

        Some(Invoice {
            source: Source::Indy,
            reference: self.reference(),
            customer: self.customer(),
            issued: self.header_value("Émise le ").and_then(StrExt::date),
            due: self.due(),
            lines,
            subtotal,
            discount,
            net,
            vat: vat.money()?,
            total: total.money()?,
        })
    }
}

impl RowExt for Row<'_> {
    fn starts_summary(&self) -> bool {
        matches!(self, [.., Cell(_, label), _] if label.matches_label("Total HT"))
    }

    fn line(&self) -> Option<Line> {
        let [description, quantity, price, vat, total] = self else {
            return None;
        };

        let vat = vat.1.strip_suffix('%')?.trim_end().number(2..=2)?;

        if !(Decimal::ZERO..=Decimal::ONE_HUNDRED).contains(&vat) {
            return None;
        }

        Some(Line {
            description: description.1.clone(),
            quantity: quantity.1.number(0..=4)?,
            unit_price: price.1.strip_suffix('€')?.trim_end().number(2..=4)?,
            vat_rate: vat / Decimal::ONE_HUNDRED,
            total: total.1.money()?,
        })
    }
}

impl StrExt for str {
    fn matches_label(&self, expected: &str) -> bool {
        self.split_whitespace().eq(expected.split_whitespace())
    }

    fn date(&self) -> Option<Date> {
        Date::parse(self, format_description!("[day]/[month]/[year]")).ok()
    }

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

#[cfg(test)]
mod tests {
    use std::fmt::Write;

    use acebau_unit::Decimal;
    use lopdf::{Document, Object, Stream, dictionary, text_string};
    use time::macros::date;

    use crate::{
        invoice::{IndyFormat, Invoice, InvoiceFormat, Line, Source},
        pdf::Pdf,
    };

    const ITEMS: &str = "0 Coordonnées|240 Conditions
140 Atelier Mauve|505 Boutique Étoile
60 Facture F-203105-42
60 Émise le 07/05/2031
60 Libellé|320 Quantité|420 Prix unitaire HT|560 TVA|675 Total HT
60 Vase - sable|390 3|460 12,3456 €|555 20,00 %|675 37,04 €
60 Coupe|390 1|460 10,96 €|555 20,00 %|675 10,96 €";

    const TOTALS: &str = "60 Échéance de paiement|450 Total\u{a0}HT|675 48,00 €
60 30 jours à compter|450 Remise\u{a0}globale (10.00%)|675 -4,80 €
60 de la date d'émission|450 Total\u{a0}HT final|675 43,20 €
450 TVA|675 8,64 €
450 Total\u{a0}TTC|675 51,84 €
600 Facture F-203105-42|700 1|720 /|740 1";

    fn preview(bytes: &[u8]) -> Option<Invoice> {
        IndyFormat::parse(&Pdf::load(bytes).ok()?)
    }

    fn pdf(application: &str, pages: &[&str]) -> Vec<u8> {
        let mut document = Document::with_version("1.7");
        let parent = document.new_object_id();
        let info = document.add_object(dictionary! { "Creator" => text_string(application) });

        let font = document.add_object(dictionary! {
            "Type" => "Font", "Subtype" => "Type1",
            "BaseFont" => "Helvetica", "Encoding" => "WinAnsiEncoding"
        });

        let mut kids = Vec::new();

        for page in pages {
            let mut content = String::new();

            for (index, row) in page.lines().enumerate() {
                let y = 40 + index * 30;

                for cell in row.split('|') {
                    let (x, text) = cell.split_once(' ').unwrap();

                    write!(content, "BT /F1 9 Tf 1 0 0 -1 {x} {y} Tm ").unwrap();

                    for (i, glyph) in text.chars().enumerate() {
                        let code = if glyph == '€' { 0x80 } else { glyph as u8 };

                        if i != 0 {
                            content.push_str("5 0 Td ");
                        }

                        write!(content, "<{code:02X}> Tj ").unwrap();
                    }

                    content.push_str("ET\n");
                }
            }

            let stream = document.add_object(Stream::new(dictionary! {}, content.into_bytes()));

            let id = document.add_object(dictionary! {
                "Type" => "Page", "Parent" => parent, "Contents" => stream,
                "Resources" => dictionary! { "Font" => dictionary! { "F1" => font } }
            });

            kids.push(Object::Reference(id));
        }

        document.objects.insert(
            parent,
            dictionary! { "Type" => "Pages", "Count" => kids.len() as i64, "Kids" => kids }.into(),
        );

        let root = document.add_object(dictionary! { "Type" => "Catalog", "Pages" => parent });
        let mut bytes = Vec::new();

        document.trailer.set("Root", root);
        document.trailer.set("Info", info);
        document.save_to(&mut bytes).unwrap();

        bytes
    }

    #[test]
    fn keeps_printed_prices_and_reconciles_an_invoice_level_discount() {
        let one = format!("{ITEMS}\n{TOTALS}");
        let two = format!("0 Coordonnées|240 Conditions\n{TOTALS}");
        let invoice = preview(&pdf("indy.fr", &[&one])).unwrap();

        assert_eq!(preview(&pdf("indy.fr", &[ITEMS, &two])).as_ref(), Some(&invoice));
        assert_eq!(invoice.source, Source::Indy);
        assert_eq!(invoice.reference.as_deref(), Some("F-203105-42"));
        assert_eq!(invoice.issued, Some(date!(2031 - 05 - 07)));
        assert_eq!(invoice.customer.as_deref(), Some("Boutique Étoile"));
        assert_eq!(invoice.due, None);
        assert_eq!(invoice.lines.len(), 2);
        assert_eq!(
            invoice.lines[0],
            Line {
                description: "Vase - sable".into(),
                quantity: Decimal::from(3),
                unit_price: Decimal::new(123456, 4),
                vat_rate: Decimal::new(2, 1),
                total: Decimal::new(3704, 2),
            }
        );
        assert_eq!(invoice.subtotal, Decimal::from(48));
        assert_eq!(invoice.discount, Some(Decimal::new(-480, 2)));
        assert_eq!(invoice.net, Decimal::new(4320, 2));
        assert_eq!(invoice.vat, Decimal::new(864, 2));
        assert_eq!(invoice.total, Decimal::new(5184, 2));
        assert!(invoice.totals_agree());
    }

    #[test]
    fn leaves_missing_fields_open_and_keeps_an_explicit_due_date() {
        let page = format!(
            "{ITEMS}
60 Échéance de paiement|450 Total\u{a0}HT|675 48,00 €
60 31/05/2031|450 TVA|675 9,60 €
450 Total\u{a0}TTC|675 57,60 €"
        )
        .replace("|505 Boutique Étoile", "")
        .replace("60 Facture F-203105-42\n", "")
        .replace("07/05/2031", "31/02/2031");

        let invoice = preview(&pdf("indy.fr", &[&page])).unwrap();

        assert_eq!(invoice.reference, None);
        assert_eq!(invoice.issued, None);
        assert_eq!(invoice.customer, None);
        assert_eq!(invoice.due, Some(date!(2031 - 05 - 31)));
        assert_eq!(invoice.discount, None);
        assert_eq!(invoice.net, invoice.subtotal);
        assert!(invoice.totals_agree());
    }

    #[test]
    fn leaves_ambiguous_details_open_and_reads_grouped_amounts() {
        let page = format!("{ITEMS}\n{TOTALS}")
            .replace("60 Émise le", "60 Facture F-203105-43\n60 Émise le")
            .replace("10,96 €", "1\u{a0}010,96 €");

        let invoice = preview(&pdf("app.indy.fr", &[&page])).unwrap();

        assert_eq!(invoice.reference, None);
        assert_eq!(invoice.lines[1].total, Decimal::new(101096, 2));
        assert!(!invoice.totals_agree());
    }

    #[test]
    fn flags_inconsistent_figures_without_changing_them() {
        let page = format!("{ITEMS}\n{TOTALS}");

        for value in ["37,04", "-4,80", "8,64", "51,84"] {
            let changed = page.replace(value, if value.starts_with('-') { "-0,01" } else { "0,01" });
            let invoice = preview(&pdf("indy.fr", &[&changed])).unwrap();

            assert!(!invoice.totals_agree());
        }
    }

    #[test]
    fn falls_back_to_manual_entry_for_unknown_incomplete_or_unreadable_documents() {
        let page = format!("{ITEMS}\n{TOTALS}");

        assert!(preview(b"unreadable").is_none());
        assert!(preview(&pdf("indy.fr", &[""])).is_none());
        assert!(preview(&pdf("Other", &[&page])).is_none());
        assert!(preview(&pdf("indy.fr", &[ITEMS])).is_none());
        assert!(preview(&pdf("indy.fr", &[&page, ""])).is_none());
        assert!(preview(&pdf("indy.fr", &[ITEMS, TOTALS, TOTALS])).is_none());

        for changed in [
            page.replace("Libellé", "Autre"),
            page.replace("|390 3", ""),
            page.replace("12,3456", "1 2,3456"),
            page.replace("20,00 %", "120,00 %"),
            page.replace("10,96 €", "1234567890123456,96 €"),
            page.replace("-4,80", "4,80"),
            page.replace("43,20 €", "43,20 USD"),
            page.replace("8,64", "864"),
            page.replace("51,84 €", "51,84 $"),
        ] {
            assert!(preview(&pdf("indy.fr", &[&changed])).is_none());
        }
    }
}
