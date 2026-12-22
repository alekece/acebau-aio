use acebau_unit::Decimal;
use time::{Date, Month};

use crate::{
    Error,
    Error::{Balance, Rejected, Totals, Unsupported},
    Movement, Pdf, Source, Statement, StatementFormat,
    pdf::Page,
};

/// French Revolut Pro PDF statements in euros, with a French IBAN.
pub struct RevolutFormat;

impl StatementFormat for RevolutFormat {
    type Document = Pdf;

    fn parse(pdf: &Pdf) -> Result<Vec<Statement>, Error> {
        let mut pages = pdf.pages().enumerate();
        let mut statements = Vec::new();

        while let Some((index, page)) = pages.next() {
            let first = page?;
            let count = Self::pagination(&first, 1)?;
            let mut statement = Self::first_page(&first, index + 1)?;

            for expected in 2..=count {
                let (number, page) = pages.next().ok_or(Unsupported)?;
                let page = page?;

                if Self::pagination(&page, expected)? != count {
                    return Err(Unsupported);
                }

                statement.movements.extend(Self::movements(page.lines(), number + 1)?);
            }

            Self::reconcile(&statement, index + 1)?;
            statements.push(statement);
        }

        if statements.is_empty() {
            return Err(Unsupported);
        }

        Ok(statements)
    }
}

impl RevolutFormat {
    fn reconcile(statement: &Statement, page: usize) -> Result<(), Error> {
        let opening = RunningTotals {
            balance: statement.opening,
            incoming: Decimal::ZERO,
            outgoing: Decimal::ZERO,
        };

        let totals = statement.movements.iter().try_fold(opening, |totals, movement| {
            if !(statement.start..=statement.end).contains(&movement.date) {
                return Err(Rejected(movement.source));
            }

            totals.apply(movement)
        })?;

        if statement.start > statement.end
            || totals.balance != statement.closing
            || totals.incoming != statement.incoming
            || totals.outgoing != statement.outgoing
        {
            return Err(Totals { page });
        }

        Ok(())
    }

    fn money(value: &str) -> Option<Decimal> {
        let (whole, cents) = value.strip_suffix('€')?.trim_end().split_once(',')?;
        let digits = whole.strip_prefix('-').unwrap_or(whole);

        if digits.is_empty()
            || digits.len() > 15
            || cents.len() != 2
            || !digits.bytes().chain(cents.bytes()).all(|b| b.is_ascii_digit())
        {
            return None;
        }

        Decimal::from_str_exact(&format!("{whole}.{cents}")).ok()
    }

    fn date(value: &str) -> Option<Date> {
        let mut parts = value.split_whitespace();
        let day = parts.next()?.parse().ok()?;
        let month = match parts.next()? {
            "janv." | "janvier" => Month::January,
            "févr." | "février" => Month::February,
            "mars" => Month::March,
            "avr." | "avril" => Month::April,
            "mai" => Month::May,
            "juin" => Month::June,
            "juil." | "juillet" => Month::July,
            "août" => Month::August,
            "sept." | "septembre" => Month::September,
            "oct." | "octobre" => Month::October,
            "nov." | "novembre" => Month::November,
            "déc." | "décembre" => Month::December,
            _ => return None,
        };
        let year = parts.next()?;

        if year.len() != 4 || !year.bytes().all(|digit| digit.is_ascii_digit()) || parts.next().is_some() {
            return None;
        }

        Date::from_calendar_date(year.parse().ok()?, month, day).ok()
    }

    fn signed_amount(column: i32, value: &str) -> Option<Decimal> {
        let amount = Self::money(value).filter(|amount| *amount > Decimal::ZERO)?;

        match column {
            335 => Some(-amount),
            417 => Some(amount),
            _ => None,
        }
    }

    fn movement(source: Source, cells: &[(i32, String)]) -> Option<Movement> {
        let [(43, date), (125, description), (column, amount), (480..=550, balance)] = cells else {
            return None;
        };

        Some(Movement {
            source,
            date: Self::date(date)?,
            description: description.clone(),
            amount: Self::signed_amount(*column, amount)?,
            fee: None,
            balance: Self::money(balance)?,
        })
    }

    fn pagination(layout: &Page, expected: usize) -> Result<usize, Error> {
        let mut footer = layout
            .lines()
            .find(|(y, _)| (25..=32).contains(y))
            .map(|(_, cells)| cells)
            .ok_or(Unsupported)?
            .iter()
            .rev()
            .map(|(_, text)| text.as_str());
        let total = footer.next().and_then(|v| v.parse().ok()).ok_or(Unsupported)?;

        if (expected > 1
            && layout
                .lines()
                .any(|(_, cells)| cells.iter().any(|(x, text)| *x == 353 && text == "IBAN")))
            || total < expected
            || footer.next() != Some("sur")
            || footer.next().and_then(|v| v.parse().ok()) != Some(expected)
            || footer.next() != Some("Page")
            || !layout
                .lines()
                .any(|(_, cells)| matches!(cells, [(452, label)] if label == "Relevé EUR"))
        {
            return Err(Unsupported);
        }

        Ok(total)
    }

    fn iban(layout: &Page) -> Result<String, Error> {
        let mut labels = layout
            .lines()
            .map(|(_, cells)| cells)
            .filter(|cells| cells.iter().any(|(x, text)| *x == 353 && text == "IBAN"));
        let cells = labels.next().ok_or(Unsupported)?;

        if labels.next().is_some() {
            return Err(Unsupported);
        }

        let value = match cells {
            [(353, _), (376, value)] | [(40, _), (353, _), (376, value)] => value,
            _ => return Err(Unsupported),
        };
        let iban = value.replace(' ', "");
        let bytes = iban.as_bytes();

        if bytes.len() != 27
            || &bytes[..2] != b"FR"
            || !bytes[2..14].iter().all(u8::is_ascii_digit)
            || !bytes[14..25]
                .iter()
                .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
            || !bytes[25..].iter().all(u8::is_ascii_digit)
        {
            return Err(Unsupported);
        }

        let remainder = bytes[4..].iter().chain(&bytes[..4]).fold(0u32, |remainder, &b| {
            if b.is_ascii_digit() {
                (remainder * 10 + u32::from(b - b'0')) % 97
            } else {
                (remainder * 100 + u32::from(b - b'A' + 10)) % 97
            }
        });

        if remainder != 1 {
            return Err(Unsupported);
        }

        Ok(iban)
    }

    fn period(text: &str) -> Option<(Date, Date)> {
        let (start, end) = text.split_once(" à ")?;

        Some((Self::date(start)?, Self::date(end)?))
    }

    fn first_page(layout: &Page, page: usize) -> Result<Statement, Error> {
        let iban = Self::iban(layout)?;

        let mut rows = layout.lines();

        let mut summary_rows = rows.by_ref().take_while(|(_, cells)| {
            !cells
                .iter()
                .any(|(x, text)| *x == 43 && (text == "Date" || Self::date(text).is_some()))
        });

        let (_, summary) = summary_rows
            .find(|(_, cells)| matches!(cells, [(40, label), ..] if label == "Résumé du solde"))
            .ok_or(Unsupported)?;

        let (_, pro) = summary_rows
            .find(|(_, cells)| matches!(cells, [(43, label), ..] if label == "Pro"))
            .ok_or(Unsupported)?;

        let [
            (43, _),
            (253, opening),
            (335, outgoing),
            (417, incoming),
            (480..=550, closing),
        ] = pro
        else {
            return Err(Unsupported);
        };

        let (_, total) = summary_rows.next().ok_or(Unsupported)?;

        if !matches!(total, [(43, label), ..] if label == "Total") || pro[1..] != total[1..] {
            return Err(Totals { page });
        }

        let (start, end) = rows
            .by_ref()
            .take_while(|(_, cells)| !Self::has_transaction_cells(cells))
            .find_map(|(_, cells)| match cells {
                [(40, title)] => Self::period(title.strip_prefix("Transactions Pro de ")?),
                _ => None,
            })
            .ok_or(Unsupported)?;

        if let [_, (_, range)] = summary
            && range.strip_prefix("De ").and_then(Self::period) != Some((start, end))
        {
            return Err(Unsupported);
        }

        Ok(Statement {
            iban,
            currency: "EUR",
            start,
            end,
            opening: Self::money(opening).ok_or(Unsupported)?,
            closing: Self::money(closing).ok_or(Unsupported)?,
            incoming: Self::money(incoming).ok_or(Unsupported)?,
            outgoing: Self::money(outgoing).ok_or(Unsupported)?,
            movements: Self::movements(rows, page)?,
        })
    }

    fn has_transaction_cells(cells: &[(i32, String)]) -> bool {
        cells.iter().any(|(x, text)| {
            matches!(x, 43 | 125 | 335 | 417) || ((480..=550).contains(x) && Self::money(text).is_some())
        })
    }

    fn movements<'a>(
        mut rows: impl Iterator<Item = (i32, &'a [(i32, String)])>,
        page: usize,
    ) -> Result<Vec<Movement>, Error> {
        let header = [
            (43, "Date"),
            (125, "Description"),
            (335, "Argent sortant"),
            (417, "Argent entrant"),
            (535, "Solde"),
        ];

        let (_, cells) = rows
            .find(|(_, cells)| Self::has_transaction_cells(cells))
            .ok_or(Unsupported)?;

        if !cells.iter().map(|(x, text)| (*x, text.as_str())).eq(header) {
            return Err(Unsupported);
        }

        let mut movements: Vec<Movement> = Vec::new();

        for (y, cells) in rows {
            if y <= 120 {
                if Self::has_transaction_cells(cells) {
                    return Err(Unsupported);
                }

                continue;
            }

            let source = Source {
                page,
                row: movements.len() + 1,
            };

            match cells {
                [(125, detail), rest @ ..] => {
                    let movement = movements.last_mut().ok_or(Rejected(source))?;

                    Self::append_detail(movement, detail, rest)?;
                }
                _ => movements.push(Self::movement(source, cells).ok_or(Rejected(source))?),
            }
        }

        Ok(movements)
    }

    fn append_detail(movement: &mut Movement, detail: &str, rest: &[(i32, String)]) -> Result<(), Error> {
        let rejected = || Rejected(movement.source);

        if let Some(value) = detail.strip_prefix("Frais:") {
            let [(column, gross)] = rest else {
                return Err(rejected());
            };

            let fee = Self::money(value.trim_start()).ok_or_else(rejected)?;
            let gross = Self::signed_amount(*column, gross).ok_or_else(rejected)?;

            if movement.fee.is_some()
                || fee < Decimal::ZERO
                || gross.is_sign_negative() != movement.amount.is_sign_negative()
                || gross - fee != movement.amount
            {
                return Err(rejected());
            }

            movement.fee = Some(fee);
        } else {
            movement.description.push('\n');
            movement.description.push_str(detail);

            match rest {
                [] => {}
                [(335 | 417, converted)] if detail.starts_with("Taux Revolut = ") && !converted.ends_with('€') => {
                    movement.description.push('\n');
                    movement.description.push_str(converted);
                }
                _ => return Err(rejected()),
            }
        }

        Ok(())
    }
}

struct RunningTotals {
    balance: Decimal,
    incoming: Decimal,
    outgoing: Decimal,
}

impl RunningTotals {
    fn apply(mut self, movement: &Movement) -> Result<Self, Error> {
        self.balance += movement.amount;

        if self.balance != movement.balance {
            return Err(Balance(movement.source));
        }

        if movement.amount.is_sign_negative() {
            self.outgoing -= movement.amount;
        } else {
            // The summary counts the gross credit as income and its fee as an outflow.
            let fee = movement.fee.unwrap_or_default();

            self.incoming += movement.amount + fee;
            self.outgoing += fee;
        }

        Ok(self)
    }
}

#[cfg(test)]
mod tests {
    use std::fmt::Write;

    use acebau_unit::Decimal;
    use lopdf::{Document, Object, Stream, dictionary};
    use time::{Date, Month};

    use crate::{
        Error,
        Error::{Balance, Rejected, Totals, Unsupported},
        Pdf, RevolutFormat, Source, Statement, StatementFormat,
    };

    const SUMMARY: &str = "665 353 IBAN
665 376 FR7600000000000000000000000
587 40 Résumé du solde
529 43 Pro
529 253 100,00€
529 335 20,30€
529 417 5,00€
529 522 84,70€
510 43 Total
510 253 100,00€
510 335 20,30€
510 417 5,00€
510 522 84,70€
446 40 Transactions Pro de 1 février 2030 à 28 février 2030";

    const HEADER: &str = "757 452 Relevé EUR
420 43 Date
420 125 Description
420 335 Argent sortant
420 417 Argent entrant
420 535 Solde
30 505 Page
30 531 sur
30 546 2";

    const DEBITS: &str = "30 526 1
400 43 2 févr. 2030
400 125 Atelier
400 335 10,10€
400 531 89,90€
390 125 Carte
375 43 2 févr. 2030
375 125 Atelier
375 335 10,10€
375 531 79,80€
365 125 Carte";

    const CREDIT: &str = "30 526 2
400 43 3 févr. 2030
400 125 Vente
400 417 4,90€
400 531 84,70€
390 125 Frais: 0,10€
390 417 5,00€";

    fn pdf(pages: &[&str]) -> Pdf {
        pdf_with_fonts(pages, 1)
    }

    fn pdf_with_fonts(pages: &[&str], count: usize) -> Pdf {
        let mut doc = Document::with_version("1.7");
        let parent = doc.new_object_id();
        let font = doc.add_object(dictionary! {
            "Type" => "Font",
            "Subtype" => "Type1",
            "BaseFont" => "Helvetica",
            "Encoding" => "WinAnsiEncoding"
        });
        let mut fonts = dictionary! {};
        let mut kids = Vec::new();

        for index in 1..=count {
            fonts.set(format!("F{index}"), font);
        }

        for page in pages {
            let mut content = String::new();

            for line in page.lines() {
                let (y, cell) = line.split_once(' ').unwrap();
                let (x, text) = cell.split_once(' ').unwrap();

                writeln!(content, "BT /F1 9 Tf 1 0 0 1 {x} {y} Tm ({text}) Tj ET").unwrap();
            }

            let bytes = content.chars().map(|c| if c == '€' { 0x80 } else { c as u8 }).collect();
            let stream = doc.add_object(Stream::new(dictionary! {}, bytes));
            let id = doc.add_object(dictionary! {
                "Type" => "Page",
                "Parent" => parent,
                "MediaBox" => vec![0.into(),0.into(),595.into(),842.into()],
                "Resources" => dictionary!{"Font" => fonts.clone()},
                "Contents" => stream
            });

            kids.push(Object::Reference(id));
        }

        doc.objects.insert(
            parent,
            dictionary! {"Type"=>"Pages","Count"=>kids.len() as i64,"Kids"=>kids}.into(),
        );
        let root = doc.add_object(dictionary! {"Type"=>"Catalog","Pages"=>parent});
        let mut bytes = Vec::new();

        doc.trailer.set("Root", root);
        doc.save_to(&mut bytes).unwrap();

        Pdf::load(&bytes).unwrap()
    }

    #[test]
    fn separates_sections_and_identical_payments() {
        let first = format!("{SUMMARY}\n{HEADER}\n{DEBITS}");
        let second = format!("{HEADER}\n{CREDIT}");
        let document = pdf(&[&first, &second, &first, &second]);
        let sections = parse_twice::<RevolutFormat>(&document).unwrap();

        assert_eq!(sections.len(), 2);

        let statement = &sections[0];
        let movements = &statement.movements;

        assert_eq!(statement.iban, "FR7600000000000000000000000");
        assert_eq!(statement.currency, "EUR");
        assert_eq!(statement.opening, Decimal::from(100));
        assert_eq!(statement.closing, Decimal::new(8470, 2));
        assert_eq!(movements.len(), 3);

        for (index, movement) in movements[..2].iter().enumerate() {
            assert_eq!(
                movement.date,
                Date::from_calendar_date(2030, Month::February, 2).unwrap()
            );
            assert_eq!(movement.amount, Decimal::new(-1010, 2));
            assert_eq!(
                movement.source,
                Source {
                    page: 1,
                    row: index + 1
                }
            );
            assert_eq!(movement.description, "Atelier\nCarte");
        }

        assert_eq!(movements[1].balance, Decimal::new(7980, 2));
        assert_eq!(movements[2].amount, Decimal::new(490, 2));
        assert_eq!(sections[1].movements[2].source, Source { page: 4, row: 1 });
    }

    #[test]
    fn rejects_the_whole_document() {
        let first = format!("{SUMMARY}\n{HEADER}\n{DEBITS}");
        let second = format!("{HEADER}\n{CREDIT}");
        let source = Source { page: 1, row: 2 };

        for (from, to, error) in [
            ("375 335 10,10€", "375 335 10,1€", Rejected(source)),
            ("79,80€", "79,81€", Balance(source)),
            ("84,70€", "84,71€", Totals { page: 1 }),
            ("20,30€", "20,20€", Totals { page: 1 }),
            ("Relevé EUR", "Relevé USD", Unsupported),
            (
                "FR7600000000000000000000000",
                "FR0000000000000000000000000",
                Unsupported,
            ),
            (
                "665 353 IBAN",
                "665 353 IBAN\n650 353 IBAN\n650 376 FR7600000000000000000000000",
                Unsupported,
            ),
            ("30 526 1", "30 526 1\n100 43 Date", Unsupported),
            ("2 févr.", "31 févr.", Rejected(Source { page: 1, row: 1 })),
        ] {
            assert_eq!(
                RevolutFormat::parse(&pdf(&[&first.replace(from, to), &second])),
                Err(error)
            );
        }

        let duplicate_iban = second.replace(
            "30 526 2",
            "30 526 2\n650 353 IBAN\n650 376 FR7600000000000000000000000",
        );

        assert_eq!(RevolutFormat::parse(&pdf(&[&first, &duplicate_iban])), Err(Unsupported));

        let description = second.replace("400 125 Vente", "400 125 IBAN");

        assert!(RevolutFormat::parse(&pdf(&[&first, &description])).is_ok());

        assert_eq!(RevolutFormat::parse(&pdf(&[&first, &second, &first])), Err(Unsupported));
        assert_eq!(
            RevolutFormat::parse(&pdf_with_fonts(&[&first, &second], 9)),
            Err(Unsupported)
        );
    }

    #[test]
    fn rejects_conflicting_periods_and_rows_above_the_header() {
        let first = format!("{SUMMARY}\n{HEADER}\n{DEBITS}");
        let second = format!("{HEADER}\n{CREDIT}");
        let misplaced = "430 43 2 févr. 2030\n430 125 Atelier\n430 335 10,10€";

        for (header, row) in [(630, 620), (570, 560), (490, 480)] {
            let table = format!(
                "{header} 43 Date
{header} 125 Description
{header} 335 Argent sortant
{header} 417 Argent entrant
{header} 535 Solde
{row} 43 2 févr. 2030
{row} 125 Atelier
{row} 335 10,10€
{row} 531 89,90€"
            );

            let duplicate = format!("{first}\n{table}");

            assert_eq!(RevolutFormat::parse(&pdf(&[&duplicate, &second])), Err(Unsupported));
        }

        for pages in [
            [
                format!("{first}\n680 43 2 févr. 2030\n680 125 Atelier\n680 335 10,10€"),
                second.clone(),
            ],
            [
                format!("{first}\n587 346 De 1 janvier 2030 à 31 janvier 2030"),
                second.clone(),
            ],
            [format!("{first}\n{misplaced}"), second.clone()],
            [first, format!("{second}\n{misplaced}")],
        ] {
            assert_eq!(RevolutFormat::parse(&pdf(&[&pages[0], &pages[1]])), Err(Unsupported));
        }
    }

    #[test]
    fn validates_iban_and_footer_cells() {
        let first = format!("{SUMMARY}\n{HEADER}\n{DEBITS}");
        let second = format!("{HEADER}\n{CREDIT}");
        let addressed = first.replace(
            "665 353 IBAN",
            "665 40 Adresse fictive\n665 353 IBAN\n645 353 BIC\n645 376 BICFICTIF",
        );

        assert!(RevolutFormat::parse(&pdf(&[&addressed, &second])).is_ok());

        for extra in ["665 353 Autre", "665 376 Autre", "665 40 Autre", "665 125 Autre"] {
            let invalid = addressed.replace("665 353 IBAN", &format!("{extra}\n665 353 IBAN"));

            assert_eq!(RevolutFormat::parse(&pdf(&[&invalid, &second])), Err(Unsupported));
        }

        for extra in [
            "90 43 Date",
            "90 125 Texte",
            "90 335 1,00€",
            "90 417 1,00€",
            "90 531 1,00€",
        ] {
            let invalid = first.replace("30 526 1", &format!("30 526 1\n{extra}"));

            assert_eq!(RevolutFormat::parse(&pdf(&[&invalid, &second])), Err(Unsupported));
        }
    }

    #[test]
    fn reads_both_accounts_in_a_french_euro_statement() {
        let pdf = Pdf::load(include_bytes!("../../tests/fixtures/revolut_pro_fr_eur.pdf")).unwrap();
        let statements = parse_twice::<RevolutFormat>(&pdf).unwrap();
        let [first, second] = statements.as_slice() else {
            panic!("expected two accounts");
        };

        assert_ne!(first.iban, second.iban);
        assert_eq!(first.movements.len(), 14);
        assert_eq!(first.opening, Decimal::from(250));
        assert_eq!(first.outgoing, Decimal::from(228));
        assert_eq!(first.incoming, Decimal::from(520));
        assert_eq!(first.closing, Decimal::from(542));
        assert_eq!(first.movements[3].amount, Decimal::new(7425, 2));
        assert_eq!(first.movements[3].fee, Some(Decimal::new(75, 2)));
        assert_eq!(first.movements[3].description, "Encaissement");
        assert_eq!(first.movements[7].source, Source { page: 2, row: 1 });
        assert_eq!(second.movements.len(), 4);
        assert_eq!(second.movements[0].source, Source { page: 3, row: 1 });
        assert_eq!(second.closing, Decimal::from(185));
    }

    fn parse_twice<F: StatementFormat>(document: &F::Document) -> Result<Vec<Statement>, Error> {
        let sections = F::parse(document)?;

        assert_eq!(sections, F::parse(document)?);

        Ok(sections)
    }

    #[test]
    fn distinguishes_currency_conversions_from_incomplete_movements() {
        let first = format!("{SUMMARY}\n{HEADER}\n{DEBITS}");
        let second = format!("{HEADER}\n{CREDIT}");
        let rate = "Taux Revolut = 1,00€ = 1,10$";
        let converted = format!("{first}\n350 125 {rate}\n350 335 11,11$");
        let statements = RevolutFormat::parse(&pdf(&[&converted, &second])).unwrap();

        assert_eq!(
            statements[0].movements[1].description,
            format!("Atelier\nCarte\n{rate}\n11,11$")
        );

        for column in [335, 417] {
            let incomplete = format!("{first}\n350 125 Atelier\n350 {column} 10,10€");

            assert_eq!(
                RevolutFormat::parse(&pdf(&[&incomplete, &second])),
                Err(Rejected(Source { page: 1, row: 2 }))
            );
        }
    }

    #[test]
    fn checks_fees_against_the_amount_before_fees_on_both_sides() {
        let first = format!("{SUMMARY}\n{HEADER}\n{DEBITS}\n350 125 Frais: 0,10€\n350 335 10,00€");
        let second = format!("{HEADER}\n{CREDIT}");
        let statements = RevolutFormat::parse(&pdf(&[&first, &second])).unwrap();

        assert_eq!(statements[0].movements[1].amount, Decimal::new(-1010, 2));
        assert_eq!(statements[0].movements[1].fee, Some(Decimal::new(10, 2)));
        assert_eq!(statements[0].movements[2].amount, Decimal::new(490, 2));

        let wrong_debit = first.replace("350 335 10,00€", "350 335 10,01€");

        assert_eq!(
            RevolutFormat::parse(&pdf(&[&wrong_debit, &second])),
            Err(Rejected(Source { page: 1, row: 2 }))
        );

        for detail in [
            "390 417 5,01€",
            "390 335 5,00€",
            "390 417 5,00€\n375 125 Frais: 0,10€\n375 417 5,00€",
        ] {
            let wrong_credit = second.replace("390 417 5,00€", detail);

            assert_eq!(
                RevolutFormat::parse(&pdf(&[&first, &wrong_credit])),
                Err(Rejected(Source { page: 2, row: 1 }))
            );
        }
    }

    #[test]
    fn rejects_a_movement_outside_the_statement_period() {
        let first = format!("{SUMMARY}\n{HEADER}\n{DEBITS}");
        let second = format!("{HEADER}\n{CREDIT}").replace("3 févr. 2030", "1 mars 2030");

        assert_eq!(
            RevolutFormat::parse(&pdf(&[&first, &second])),
            Err(Rejected(Source { page: 2, row: 1 }))
        );
    }
}
