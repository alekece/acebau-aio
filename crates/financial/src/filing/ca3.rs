use std::collections::BTreeMap;

use acebau_unit::Decimal;

use crate::{
    filing::{FilingFormat, FilingPreview},
    pdf::{FormLayout, Pdf},
};

/// Two-page CA3 printouts with standard-rate sales.
pub struct Ca3Format;

impl FilingFormat for Ca3Format {
    type Document = Pdf;

    fn parse(pdf: &Pdf) -> Option<FilingPreview> {
        if pdf.page_count() != 2 {
            return None;
        }

        let lines = pdf.form_text(FormLayout::JoinedGlyphs).ok()?;

        Self::figures(&lines)
    }
}

impl Ca3Format {
    fn figures(lines: &[String]) -> Option<FilingPreview> {
        // Exempt sales can leave the balance unchanged. Never silently omit them.
        if lines.iter().any(|line| matches!(line.as_str(), "E2" | "F2")) {
            return None;
        }
        let header = FilingPreview::after(lines, "Déclaration pour la période :")?;
        if !header.get(1)?.ends_with("3310–CA3") {
            return None;
        }
        let period = FilingPreview::period(header.first()?)?;
        let field = |code: &str, label: &str| {
            let values = FilingPreview::after(lines, label)?;
            let i = lines.len() - values.len();
            (lines.get(i.checked_sub(2)?)? == code).then_some(values)
        };
        let sales = FilingPreview::euros(field("A1", "Ventes, prestations de services")?.first()?)?;
        let rate = field("08", "Taux normal 20 %")?;
        let base = FilingPreview::euros(rate.first()?)?;
        let vat = FilingPreview::euros(rate.get(1)?)?;
        let mut figures = BTreeMap::from([("A1".into(), sales), ("08".into(), base)]);
        let mut deductions = Decimal::ZERO;
        for (code, label) in [
            ("19", "Biens constituant des immobilisations"),
            ("20", "Autres biens et services"),
        ] {
            if lines.iter().any(|s| s == label) {
                let amount = FilingPreview::euros(field(code, label)?.first()?)?;
                figures.insert(code.into(), amount);
                deductions = deductions.checked_add(amount)?;
            }
        }
        let total = field("32", "Total à payer")?;
        let [formula, reminder, amount, ..] = total else {
            return None;
        };
        if !formula.starts_with("(lignes 28") || !reminder.starts_with("N'oubliez pas") {
            return None;
        }
        let amount = FilingPreview::euros(amount)?;
        if sales != base || vat.checked_sub(deductions)? != amount {
            return None;
        }
        Some(FilingPreview {
            period,
            filing_date: None,
            amount,
            figures,
            social_contributions: None,
            training: None,
            versement_liberatoire: None,
        })
    }
}
#[cfg(test)]
mod tests {
    use acebau_unit::Decimal;
    use time::macros::date;

    use super::Ca3Format;
    use crate::filing::lines;

    #[test]
    fn printed_ca3_separates_the_tax_base_from_tax_due_and_ignores_the_print_date() {
        let text = "Déclaration pour la période :
Août 2030
Formulaire N° 3310–CA3
9/2/30, 11:00 AM
A1
Ventes, prestations de services
10 000
08
Taux normal 20 %
10 000
2 000
19
Biens constituant des immobilisations
200
20
Autres biens et services
30
32
Total à payer
(lignes 28 + 29 + Z5 - AB)
N'oubliez pas de joindre le règlement correspondant
1 770";
        for field in ["E2", "F2"] {
            let mixed = text.replace("08\nTaux", &format!("{field}\nExempt sales\n300\n08\nTaux"));
            assert!(Ca3Format::figures(&lines(&mixed)).is_none());
        }
        let result = Ca3Format::figures(&lines(text)).unwrap();
        assert_eq!(result.period, date!(2030 - 08 - 01));
        assert_eq!(result.filing_date, None);
        assert_eq!(result.figures["08"], Decimal::from(10000));
        assert_eq!(result.figures["19"], Decimal::from(200));
        assert_eq!(result.figures["20"], Decimal::from(30));
        assert_eq!(result.amount, Decimal::from(1770));
        assert!(Ca3Format::figures(&lines(&text.replace("1 770", "1 769"))).is_none());
        assert!(Ca3Format::figures(&lines(&text.replace("Autres biens et services", "Other"))).is_none());
        assert!(Ca3Format::figures(&lines(&text.replace("10 000", "10 00"))).is_none());
        assert!(Ca3Format::figures(&lines(&text.replace("1 770", "1 770\n32\nTotal à payer"))).is_none());
    }
}
