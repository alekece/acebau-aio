use std::fmt::Write;

use lopdf::{Document, Object, Stream, dictionary};
use rust_decimal::Decimal;
use time::{Date, Month};

use crate::{Error, RevolutProFrEur, Source, Statement, StatementFormat};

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

fn pdf(pages: &[&str]) -> Vec<u8> {
    pdf_with_fonts(pages, 1)
}

fn pdf_with_fonts(pages: &[&str], count: usize) -> Vec<u8> {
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

    bytes
}

#[test]
fn separates_sections_and_identical_payments() {
    let first = format!("{SUMMARY}\n{HEADER}\n{DEBITS}");
    let second = format!("{HEADER}\n{CREDIT}");
    let bytes = pdf(&[&first, &second, &first, &second]);
    let sections = RevolutProFrEur::read(&bytes).unwrap();

    assert_eq!(RevolutProFrEur::read(&bytes).unwrap(), sections);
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
        ("375 335 10,10€", "375 335 10,1€", Error::Rejected(source)),
        ("79,80€", "79,81€", Error::Balance(source)),
        ("84,70€", "84,71€", Error::Totals { page: 1 }),
        ("20,30€", "20,20€", Error::Totals { page: 1 }),
        ("Relevé EUR", "Relevé USD", Error::Unsupported),
        (
            "FR7600000000000000000000000",
            "FR0000000000000000000000000",
            Error::Unsupported,
        ),
        (
            "665 353 IBAN",
            "665 353 IBAN\n650 353 IBAN\n650 376 FR7600000000000000000000000",
            Error::Unsupported,
        ),
        ("30 526 1", "30 526 1\n100 43 Date", Error::Unsupported),
        ("2 févr.", "31 févr.", Error::Rejected(Source { page: 1, row: 1 })),
    ] {
        assert_eq!(
            RevolutProFrEur::read(&pdf(&[&first.replace(from, to), &second])),
            Err(error)
        );
    }

    let duplicate_iban = second.replace(
        "30 526 2",
        "30 526 2\n650 353 IBAN\n650 376 FR7600000000000000000000000",
    );
    assert_eq!(
        RevolutProFrEur::read(&pdf(&[&first, &duplicate_iban])),
        Err(Error::Unsupported)
    );
    let description = second.replace("400 125 Vente", "400 125 IBAN");
    assert!(RevolutProFrEur::read(&pdf(&[&first, &description])).is_ok());

    assert_eq!(
        RevolutProFrEur::read(&pdf(&[&first, &second, &first])),
        Err(Error::Unsupported)
    );
    assert_eq!(
        RevolutProFrEur::read(&pdf_with_fonts(&[&first, &second], 9)),
        Err(Error::Unsupported)
    );
    assert_eq!(RevolutProFrEur::read(b"not a PDF"), Err(Error::Unsupported));
}

#[test]
fn validates_iban_and_footer_cells() {
    let first = format!("{SUMMARY}\n{HEADER}\n{DEBITS}");
    let second = format!("{HEADER}\n{CREDIT}");
    let addressed = first.replace(
        "665 353 IBAN",
        "665 40 Adresse fictive\n665 353 IBAN\n645 353 BIC\n645 376 BICFICTIF",
    );

    assert!(RevolutProFrEur::read(&pdf(&[&addressed, &second])).is_ok());

    for extra in ["665 353 Autre", "665 376 Autre", "665 40 Autre", "665 125 Autre"] {
        let invalid = addressed.replace("665 353 IBAN", &format!("{extra}\n665 353 IBAN"));

        assert_eq!(
            RevolutProFrEur::read(&pdf(&[&invalid, &second])),
            Err(Error::Unsupported)
        );
    }

    for extra in [
        "90 43 Date",
        "90 125 Texte",
        "90 335 1,00€",
        "90 417 1,00€",
        "90 531 1,00€",
    ] {
        let invalid = first.replace("30 526 1", &format!("30 526 1\n{extra}"));

        assert_eq!(
            RevolutProFrEur::read(&pdf(&[&invalid, &second])),
            Err(Error::Unsupported)
        );
    }
}

#[test]
fn reads_both_accounts_in_a_french_euro_statement() {
    let bytes = include_bytes!("../../../tests/fixtures/revolut_pro_fr_eur.pdf");
    let statements = read_twice::<RevolutProFrEur>(bytes).unwrap();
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

fn read_twice<F: StatementFormat>(bytes: &[u8]) -> Result<Vec<Statement>, Error> {
    let sections = F::read(bytes)?;

    assert_eq!(sections, F::read(bytes)?);

    Ok(sections)
}

#[test]
fn checks_fees_against_the_amount_before_fees_on_both_sides() {
    let first = format!("{SUMMARY}\n{HEADER}\n{DEBITS}\n350 125 Frais: 0,10€\n350 335 10,00€");
    let second = format!("{HEADER}\n{CREDIT}");
    let statements = RevolutProFrEur::read(&pdf(&[&first, &second])).unwrap();

    assert_eq!(statements[0].movements[1].amount, Decimal::new(-1010, 2));
    assert_eq!(statements[0].movements[1].fee, Some(Decimal::new(10, 2)));
    assert_eq!(statements[0].movements[2].amount, Decimal::new(490, 2));

    let wrong_debit = first.replace("350 335 10,00€", "350 335 10,01€");

    assert_eq!(
        RevolutProFrEur::read(&pdf(&[&wrong_debit, &second])),
        Err(Error::Rejected(Source { page: 1, row: 2 }))
    );

    for detail in [
        "390 417 5,01€",
        "390 335 5,00€",
        "390 417 5,00€\n375 125 Frais: 0,10€\n375 417 5,00€",
    ] {
        let wrong_credit = second.replace("390 417 5,00€", detail);

        assert_eq!(
            RevolutProFrEur::read(&pdf(&[&first, &wrong_credit])),
            Err(Error::Rejected(Source { page: 2, row: 1 }))
        );
    }
}

#[test]
fn rejects_a_movement_outside_the_statement_period() {
    let first = format!("{SUMMARY}\n{HEADER}\n{DEBITS}");
    let second = format!("{HEADER}\n{CREDIT}").replace("3 févr. 2030", "1 mars 2030");

    assert_eq!(
        RevolutProFrEur::read(&pdf(&[&first, &second])),
        Err(Error::Rejected(Source { page: 2, row: 1 }))
    );
}
