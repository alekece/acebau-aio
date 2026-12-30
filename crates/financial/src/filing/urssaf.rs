use std::collections::BTreeMap;

use acebau_unit::Decimal;
use time::{Date, macros::format_description};

use crate::{
    filing::{FilingFormat, FilingPreview},
    pdf::{FormLayout, Pdf},
};

/// Monthly Urssaf receipts from the portal or mobile application.
pub struct UrssafFormat;

impl FilingFormat for UrssafFormat {
    type Document = Pdf;

    fn parse(pdf: &Pdf) -> Option<FilingPreview> {
        if pdf.page_count() != 1 {
            return None;
        }

        let lines = pdf.form_text(FormLayout::SeparateFields).ok()?;

        Self::portal(&lines).or_else(|| Self::mobile(&lines))
    }
}

impl UrssafFormat {
    fn turnover(goods: Decimal, services: Decimal, professional: Decimal) -> BTreeMap<String, Decimal> {
        BTreeMap::from([
            ("bic_goods".into(), goods),
            ("bic_services".into(), services),
            ("bnc_services".into(), professional),
        ])
    }

    fn portal(lines: &[String]) -> Option<FilingPreview> {
        // Older receipts use a custom font mapping for accented characters and the euro symbol.
        let normalized: Vec<_> = lines.iter().map(|s| s.replace('Ø', "é").replace('⁄', "€")).collect();
        let lines = &normalized;
        let period = FilingPreview::period(FilingPreview::after(lines, "Millésime de la déclaration")?.first()?)?;
        let date = FilingPreview::after(lines, "Date et heure de la déclaration")?
            .first()?
            .strip_prefix("le ")?
            .get(..10)?;
        let filing_date = Date::parse(date, format_description!("[day]/[month]/[year]")).ok()?;
        let money = |s: &String| FilingPreview::euros(s.strip_suffix('€')?);
        let value = |label| money(FilingPreview::after(lines, label)?.first()?);
        let figures = Self::turnover(
            value("Chiffre d’affaires des ventes de marchandises")?,
            value("Chiffre d’affaires des prestations de services commerciales ou artisanales")?,
            value("Chiffre d’affaires des autres prestations de services")?,
        );
        let charges = FilingPreview::after(lines, "Cotisations et contributions")?;
        let [
            bic,
            _,
            goods,
            _,
            bnc,
            _,
            training,
            _,
            a,
            b,
            c,
            cfp,
            total,
            deduction,
            discount,
            due,
            balance,
            ..,
        ] = charges
        else {
            return None;
        };
        if !bic.contains("(BIC)")
            || !goods.contains("Vente de marchandises")
            || !bnc.contains("(BNC)")
            || !training.contains("Formation")
            || deduction != "Déduction éventuelle"
            || !due.starts_with("Montant")
        {
            return None;
        }
        let social = money(a)?.checked_add(money(b)?)?.checked_add(money(c)?)?;
        let training = money(cfp)?;
        let amount = money(balance)?;
        if social.checked_add(training)? != money(total)? || money(total)?.checked_sub(money(discount)?)? != amount {
            return None;
        }
        Some(FilingPreview {
            period,
            filing_date: Some(filing_date),
            amount,
            figures,
            social_contributions: Some(social),
            training: Some(training),
            versement_liberatoire: None,
        })
    }

    fn mobile(lines: &[String]) -> Option<FilingPreview> {
        let period = FilingPreview::period(lines.get(1)?.strip_prefix("Régime micro-social simplifié - ")?)?;
        let text = lines.join(" ");
        let unique_tail = |label: &str| {
            let (_, tail) = text.split_once(label)?;
            (!tail.contains(label)).then_some(tail)
        };
        let totals = unique_tail("Montant totaux")?;
        let mut values = totals.split('€');
        let mut next = || FilingPreview::euros(values.next()?);
        let revenue = next()?;
        let amount = next()?;
        let social = next()?;
        let training = next()?;
        let tax = next()?;
        let value = |label: &str| FilingPreview::euros(unique_tail(label)?.split_once('€')?.0);
        let figures = Self::turnover(value("(BIC ventes)")?, value("(BIC prestations)")?, value("(BNC)")?);
        if value("(LMTC)")? != Decimal::ZERO
            || figures
                .values()
                .copied()
                .try_fold(Decimal::ZERO, Decimal::checked_add)?
                != revenue
            || social.checked_add(training)?.checked_add(tax)? != amount
        {
            return None;
        }
        Some(FilingPreview {
            period,
            filing_date: None,
            amount,
            figures,
            social_contributions: Some(social),
            training: Some(training),
            versement_liberatoire: Some(tax),
        })
    }
}

#[cfg(test)]
mod tests {
    use acebau_unit::Decimal;
    use time::macros::date;

    use super::UrssafFormat;
    use crate::filing::lines;

    #[test]
    fn portal_receipt_uses_the_filing_date_and_balance_after_deductions() {
        let text = "MillØsime de la dØclaration
DØcembre 2030
Date et heure d’ØchØance
le 31/01/2031  23:59
Date et heure de la dØclaration
le 07/01/203110:59
Chiffre d’affaires des ventes de marchandises
450 ⁄
Chiffre d’affaires des prestations de services commerciales ou artisanales
350 ⁄
Chiffre d’affaires des autres prestations de services
0 ⁄
Cotisations et contributions
Prestations de services (BIC)
10%
Vente de marchandises
10%
Prestations de services (BNC)
10%
Formation artisan obligatoire
1%
35 ⁄
45 ⁄
0 ⁄
8 ⁄
88 ⁄
DØduction Øventuelle
2 ⁄
Montant  payer
86 ⁄
Paiement(s) effectuØ(s)
60 ⁄";
        let result = UrssafFormat::portal(&lines(text)).unwrap();
        assert_eq!(result.period, date!(2030 - 12 - 01));
        assert_eq!(result.filing_date, Some(date!(2031 - 01 - 07)));
        assert_eq!(result.figures["bic_services"], Decimal::from(350));
        assert_eq!(result.figures["bic_goods"], Decimal::from(450));
        assert_eq!(result.social_contributions, Some(Decimal::from(80)));
        assert_eq!(result.training, Some(Decimal::from(8)));
        assert_eq!(result.versement_liberatoire, None);
        assert_eq!(result.amount, Decimal::from(86));
        assert!(UrssafFormat::portal(&lines(&text.replace("86 ⁄", "invalid"))).is_none());
    }

    #[test]
    fn mobile_receipt_validates_turnover_and_charges_separately() {
        let text = "Récapitulatif de votre déclaration en ligne
Régime micro-social simplifié - mars 2030
Montant totaux700 €80 €70 €3 €7 €
(BIC prestations)
300 €40 €
(BIC ventes)
400 €40 €
(BNC)
0 €0 €
(LMTC)
0 €0 €";
        let result = UrssafFormat::mobile(&lines(text)).unwrap();
        assert_eq!(result.figures["bic_goods"], Decimal::from(400));
        assert_eq!(result.versement_liberatoire, Some(Decimal::from(7)));
        assert_eq!(result.filing_date, None);
        for invalid in [
            text.replace("400", "401"),
            text.replace("70 €", "71 €"),
            text.replace("(LMTC)\n0", "(LMTC)\n1"),
        ] {
            assert!(UrssafFormat::mobile(&lines(&invalid)).is_none());
        }
    }
}
