//! Figures printed on French monthly returns, in whole euros.
use std::collections::BTreeMap;

use acebau_unit::Decimal;
use time::{Date, Month, macros::format_description};

use crate::pdf::{FormLayout, Pdf, PdfOptions};

/// A proposed transcription. A print date or a payment date is never a filing date.
#[derive(Debug)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct FilingPreview {
    pub period: Date,
    pub filing_date: Option<Date>,
    #[cfg_attr(feature="utoipa",schema(value_type=String))]
    pub amount: Decimal,
    #[cfg_attr(feature="utoipa",schema(value_type=BTreeMap<String, String>))]
    pub figures: BTreeMap<String, Decimal>,
    #[cfg_attr(feature="utoipa",schema(value_type=Option<String>))]
    pub social_contributions: Option<Decimal>,
    #[cfg_attr(feature="utoipa",schema(value_type=Option<String>))]
    pub training: Option<Decimal>,
    #[cfg_attr(feature="utoipa",schema(value_type=Option<String>))]
    pub versement_liberatoire: Option<Decimal>,
}

impl FilingPreview {
    /// Reads only the supported CA3 printout or monthly Urssaf receipt.
    /// Missing labels, ambiguous totals and unsupported layouts yield no suggestion.
    #[must_use]
    pub fn parse(bytes: &[u8]) -> Option<Self> {
        let pdf = Pdf::load_with_options(
            bytes,
            PdfOptions {
                max_pages: 2,
                ..PdfOptions::default()
            },
        )
        .ok()?;
        if pdf.page_count() == 2 {
            Self::ca3(&pdf.form_text(FormLayout::JoinedGlyphs).ok()?)
        } else {
            let lines = pdf.form_text(FormLayout::SeparateFields).ok()?;
            Self::urssaf(&lines).or_else(|| Self::mobile(&lines))
        }
    }

    /// Whether this is a CA3 rather than an Urssaf return.
    #[must_use]
    pub fn is_ca3(&self) -> bool {
        self.figures.contains_key("A1")
    }

    fn period(raw: &str) -> Option<Date> {
        let (month, year) = raw.split_once(' ')?;
        let names = [
            "janvier",
            "février",
            "mars",
            "avril",
            "mai",
            "juin",
            "juillet",
            "août",
            "septembre",
            "octobre",
            "novembre",
            "décembre",
        ];
        let name = month.to_lowercase();
        let index = names.iter().position(|&s| s == name)?;
        let month = Month::try_from(u8::try_from(index + 1).ok()?).ok()?;
        Date::from_calendar_date(year.parse().ok()?, month, 1).ok()
    }

    fn euros(raw: &str) -> Option<Decimal> {
        let mut groups = raw.split_whitespace();
        let first = groups.next()?;
        if !first.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        groups.try_fold(first.parse::<Decimal>().ok()?, |sum, group| {
            if group.len() != 3 || !group.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            sum.checked_mul(Decimal::from(1000))?.checked_add(group.parse().ok()?)
        })
    }

    fn after<'a>(lines: &'a [String], label: &str) -> Option<&'a [String]> {
        let mut hits = lines.iter().enumerate().filter(|(_, s)| s.as_str() == label);
        let (i, _) = hits.next()?;
        hits.next().is_none().then_some(&lines[i + 1..])
    }

    fn ca3(lines: &[String]) -> Option<FilingPreview> {
        // Exempt sales can leave the balance unchanged. Never silently omit them.
        if lines.iter().any(|line| matches!(line.as_str(), "E2" | "F2")) {
            return None;
        }
        let header = Self::after(lines, "Déclaration pour la période :")?;
        if !header.get(1)?.ends_with("3310–CA3") {
            return None;
        }
        let period = Self::period(header.first()?)?;
        let field = |code: &str, label: &str| {
            let values = Self::after(lines, label)?;
            let i = lines.len() - values.len();
            (lines.get(i.checked_sub(2)?)? == code).then_some(values)
        };
        let sales = Self::euros(field("A1", "Ventes, prestations de services")?.first()?)?;
        let rate = field("08", "Taux normal 20 %")?;
        let base = Self::euros(rate.first()?)?;
        let vat = Self::euros(rate.get(1)?)?;
        let mut figures = BTreeMap::from([("A1".into(), sales), ("08".into(), base)]);
        let mut deductions = Decimal::ZERO;
        for (code, label) in [
            ("19", "Biens constituant des immobilisations"),
            ("20", "Autres biens et services"),
        ] {
            if lines.iter().any(|s| s == label) {
                let amount = Self::euros(field(code, label)?.first()?)?;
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
        let amount = Self::euros(amount)?;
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

    fn turnover(goods: Decimal, services: Decimal, professional: Decimal) -> BTreeMap<String, Decimal> {
        BTreeMap::from([
            ("bic_goods".into(), goods),
            ("bic_services".into(), services),
            ("bnc_services".into(), professional),
        ])
    }

    fn urssaf(lines: &[String]) -> Option<FilingPreview> {
        // Older receipts use a custom font mapping for accented characters and the euro symbol.
        let normalized: Vec<_> = lines.iter().map(|s| s.replace('Ø', "é").replace('⁄', "€")).collect();
        let lines = &normalized;
        let period = Self::period(Self::after(lines, "Millésime de la déclaration")?.first()?)?;
        let date = Self::after(lines, "Date et heure de la déclaration")?
            .first()?
            .strip_prefix("le ")?
            .get(..10)?;
        let filing_date = Date::parse(date, format_description!("[day]/[month]/[year]")).ok()?;
        let money = |s: &String| Self::euros(s.strip_suffix('€')?);
        let value = |label| money(Self::after(lines, label)?.first()?);
        let figures = Self::turnover(
            value("Chiffre d’affaires des ventes de marchandises")?,
            value("Chiffre d’affaires des prestations de services commerciales ou artisanales")?,
            value("Chiffre d’affaires des autres prestations de services")?,
        );
        let charges = Self::after(lines, "Cotisations et contributions")?;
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
        let period = Self::period(lines.get(1)?.strip_prefix("Régime micro-social simplifié - ")?)?;
        let text = lines.join(" ");
        let unique_tail = |label: &str| {
            let (_, tail) = text.split_once(label)?;
            (!tail.contains(label)).then_some(tail)
        };
        let totals = unique_tail("Montant totaux")?;
        let mut values = totals.split('€');
        let mut next = || Self::euros(values.next()?);
        let revenue = next()?;
        let amount = next()?;
        let social = next()?;
        let training = next()?;
        let tax = next()?;
        let value = |label: &str| Self::euros(unique_tail(label)?.split_once('€')?.0);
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
    use time::macros::date;

    use super::*;

    fn lines(text: &str) -> Vec<String> {
        text.lines().map(str::to_owned).collect()
    }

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
            assert!(FilingPreview::ca3(&lines(&mixed)).is_none());
        }
        let result = FilingPreview::ca3(&lines(text)).unwrap();
        assert_eq!(result.period, date!(2030 - 08 - 01));
        assert_eq!(result.filing_date, None);
        assert_eq!(result.figures["08"], Decimal::from(10000));
        assert_eq!(result.figures["19"], Decimal::from(200));
        assert_eq!(result.figures["20"], Decimal::from(30));
        assert_eq!(result.amount, Decimal::from(1770));
        assert!(FilingPreview::ca3(&lines(&text.replace("1 770", "1 769"))).is_none());
        assert!(FilingPreview::ca3(&lines(&text.replace("Autres biens et services", "Other"))).is_none());
        assert!(FilingPreview::ca3(&lines(&text.replace("10 000", "10 00"))).is_none());
        assert!(FilingPreview::ca3(&lines(&text.replace("1 770", "1 770\n32\nTotal à payer"))).is_none());
    }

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
        let result = FilingPreview::urssaf(&lines(text)).unwrap();
        assert_eq!(result.period, date!(2030 - 12 - 01));
        assert_eq!(result.filing_date, Some(date!(2031 - 01 - 07)));
        assert_eq!(result.figures["bic_services"], Decimal::from(350));
        assert_eq!(result.figures["bic_goods"], Decimal::from(450));
        assert_eq!(result.social_contributions, Some(Decimal::from(80)));
        assert_eq!(result.training, Some(Decimal::from(8)));
        assert_eq!(result.versement_liberatoire, None);
        assert_eq!(result.amount, Decimal::from(86));
        assert!(FilingPreview::urssaf(&lines(&text.replace("86 ⁄", "invalid"))).is_none());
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
        let result = FilingPreview::mobile(&lines(text)).unwrap();
        assert_eq!(result.figures["bic_goods"], Decimal::from(400));
        assert_eq!(result.versement_liberatoire, Some(Decimal::from(7)));
        assert_eq!(result.filing_date, None);
        for invalid in [
            text.replace("400", "401"),
            text.replace("70 €", "71 €"),
            text.replace("(LMTC)\n0", "(LMTC)\n1"),
        ] {
            assert!(FilingPreview::mobile(&lines(&invalid)).is_none());
        }
    }
}
