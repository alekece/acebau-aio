use acebau_statement::{Error, RevolutProFrEur, Source, Statement, StatementFormat};
use rust_decimal::Decimal;

#[test]
fn reads_both_accounts_in_a_french_euro_statement() {
    let bytes = include_bytes!("fixtures/revolut_pro_fr_eur.pdf");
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
