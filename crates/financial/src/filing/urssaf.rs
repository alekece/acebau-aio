use std::collections::BTreeMap;

use acebau_unit::Decimal;
use thiserror::Error;
use time::{Date, macros::format_description};
use winnow::{
    Parser, Result as ParseResult,
    combinator::terminated,
    error::{ContextError, StrContext},
    token::{rest, take_till, take_until},
};

use crate::{
    filing::{FilingFormat, FilingPreview},
    pdf::{FormLayout, Pdf},
};

/// Safe diagnostics without document text, identifiers or amounts.
#[derive(Debug, PartialEq, Eq, Error)]
pub enum UrssafError {
    #[error("unsupported Urssaf receipt")]
    Unsupported,
    #[error("missing or ambiguous {0}")]
    Missing(&'static str),
    /// One-based text run in PDF stream order, not a physical page coordinate.
    #[error("invalid {field} at text run {run}, character {column}")]
    Invalid {
        field: &'static str,
        run: usize,
        column: usize,
    },
    #[error("inconsistent {0}")]
    Inconsistent(&'static str),
}

/// Monthly Urssaf receipts from the portal or mobile application.
pub struct UrssafFormat;

impl FilingFormat for UrssafFormat {
    type Document = Pdf;

    fn parse(pdf: &Pdf) -> Option<FilingPreview> {
        Self::diagnose(pdf).ok()
    }
}

impl UrssafFormat {
    /// Reads a one-page receipt and identifies the field that prevented recognition.
    pub fn diagnose(pdf: &Pdf) -> Result<FilingPreview, UrssafError> {
        if pdf.page_count() != 1 {
            return Err(UrssafError::Unsupported);
        }
        let lines = pdf
            .form_text(FormLayout::SeparateFields)
            .map_err(|_| UrssafError::Unsupported)?;
        Self::from_runs(&lines)
    }

    fn from_runs(lines: &[String]) -> Result<FilingPreview, UrssafError> {
        // A newline separates decoded runs. An embedded one would create a false field.
        for (index, line) in lines.iter().enumerate() {
            if let Some(column) = line.chars().position(|c| matches!(c, '\n' | '\r')) {
                return Err(UrssafError::Invalid {
                    field: "text run",
                    run: index + 1,
                    column: column + 1,
                });
            }
        }

        if lines
            .get(1)
            .is_some_and(|s| s.starts_with("Régime micro-social simplifié - "))
        {
            Self::mobile(lines)
        } else if lines
            .iter()
            .any(|s| s.replace('Ø', "é") == "Millésime de la déclaration")
        {
            Self::portal(lines)
        } else {
            Err(UrssafError::Unsupported)
        }
    }

    fn amount(input: &mut &str) -> ParseResult<Decimal> {
        terminated(take_until(1.., '€').verify_map(FilingPreview::euros), '€').parse_next(input)
    }

    fn line<'a>(input: &mut &'a str) -> ParseResult<&'a str> {
        terminated(take_till(0.., '\n'), '\n').parse_next(input)
    }

    fn contribution<'a>(label: &'static str) -> impl Parser<&'a str, (), ContextError> {
        (Self::line.verify(move |s: &&str| s.contains(label)), Self::line)
            .void()
            .context(StrContext::Label(label))
    }

    fn money_line<'a>(field: &'static str) -> impl Parser<&'a str, Decimal, ContextError> {
        Self::line
            .verify_map(|s: &str| Self::amount.parse(s).ok())
            .context(StrContext::Label(field))
    }

    fn read<'a, T>(
        text: &'a str,
        label: &'static str,
        parser: impl Parser<&'a str, T, ContextError>,
    ) -> Result<T, UrssafError> {
        let missing = UrssafError::Missing(label.trim_end());
        let Some((before, tail)) = text.split_once(label) else {
            return Err(missing);
        };

        // Portal labels occupy a complete run. The mobile app packs labels and figures together.
        if tail.contains(label) || (label.ends_with('\n') && !before.is_empty() && !before.ends_with('\n')) {
            return Err(missing);
        }

        terminated(parser, rest).parse(tail).map_err(|error| {
            let field = error
                .inner()
                .context()
                .find_map(|ctx| match ctx {
                    StrContext::Label(name) => Some(*name),
                    _ => None,
                })
                .unwrap_or("receipt");
            let offset = error.offset();
            let prefix = &text[..text.len() - tail[offset..].trim_start().len()];
            UrssafError::Invalid {
                field,
                run: prefix.matches('\n').count() + 1,
                column: prefix.rsplit('\n').next().unwrap_or_default().chars().count() + 1,
            }
        })
    }

    fn turnover(goods: Decimal, services: Decimal, professional: Decimal) -> BTreeMap<String, Decimal> {
        BTreeMap::from([
            ("bic_goods".into(), goods),
            ("bic_services".into(), services),
            ("bnc_services".into(), professional),
        ])
    }

    fn portal(lines: &[String]) -> Result<FilingPreview, UrssafError> {
        // Older receipts use a custom mapping for accented characters and the euro symbol.
        let normalized: Vec<_> = lines.iter().map(|s| s.replace('Ø', "é").replace('⁄', "€")).collect();
        let text = normalized.join("\n") + "\n";
        let period = Self::read(
            &text,
            "Millésime de la déclaration\n",
            Self::line
                .verify_map(FilingPreview::period)
                .context(StrContext::Label("period")),
        )?;
        let filing_date = Self::read(
            &text,
            "Date et heure de la déclaration\n",
            Self::line
                .verify_map(|s: &str| {
                    Date::parse(
                        s.strip_prefix("le ")?.get(..10)?,
                        format_description!("[day]/[month]/[year]"),
                    )
                    .ok()
                })
                .context(StrContext::Label("filing date")),
        )?;
        let figures = Self::turnover(
            Self::read(
                &text,
                "Chiffre d’affaires des ventes de marchandises\n",
                Self::money_line("bic_goods"),
            )?,
            Self::read(
                &text,
                "Chiffre d’affaires des prestations de services commerciales ou artisanales\n",
                Self::money_line("bic_services"),
            )?,
            Self::read(
                &text,
                "Chiffre d’affaires des autres prestations de services\n",
                Self::money_line("bnc_services"),
            )?,
        );

        let (_, services, goods, professional, training, total, _, discount, _, amount) = Self::read(
            &text,
            "Cotisations et contributions\n",
            (
                (
                    Self::contribution("(BIC)"),
                    Self::contribution("Vente de marchandises"),
                    Self::contribution("(BNC)"),
                    Self::contribution("Formation"),
                )
                    .void(),
                Self::money_line("BIC services contributions"),
                Self::money_line("BIC goods contributions"),
                Self::money_line("BNC contributions"),
                Self::money_line("training"),
                Self::money_line("total contributions"),
                "Déduction éventuelle\n".context(StrContext::Label("deduction label")),
                Self::money_line("deduction"),
                Self::line
                    .verify(|s: &&str| s.starts_with("Montant"))
                    .context(StrContext::Label("balance label")),
                Self::money_line("balance"),
            ),
        )?;
        let social = services
            .checked_add(goods)
            .and_then(|sum| sum.checked_add(professional))
            .ok_or(UrssafError::Inconsistent("contributions"))?;

        if social.checked_add(training) != Some(total) || total.checked_sub(discount) != Some(amount) {
            return Err(UrssafError::Inconsistent("contributions"));
        }

        Ok(FilingPreview {
            period,
            filing_date: Some(filing_date),
            amount,
            figures,
            social_contributions: Some(social),
            training: Some(training),
            versement_liberatoire: None,
        })
    }

    fn mobile(lines: &[String]) -> Result<FilingPreview, UrssafError> {
        let period = lines
            .get(1)
            .and_then(|s| s.strip_prefix("Régime micro-social simplifié - "))
            .and_then(FilingPreview::period)
            .ok_or(UrssafError::Invalid {
                field: "period",
                run: 2,
                column: 1,
            })?;
        let text = lines.join("\n");
        let (revenue, amount, social, training, tax) = Self::read(
            &text,
            "Montant totaux",
            (
                Self::amount.context(StrContext::Label("turnover")),
                Self::amount.context(StrContext::Label("balance")),
                Self::amount.context(StrContext::Label("social contributions")),
                Self::amount.context(StrContext::Label("training")),
                Self::amount.context(StrContext::Label("versement liberatoire")),
            ),
        )?;
        let value = |label| Self::read(&text, label, Self::amount.context(StrContext::Label(label)));
        let figures = Self::turnover(value("(BIC ventes)")?, value("(BIC prestations)")?, value("(BNC)")?);
        if value("(LMTC)")? != Decimal::ZERO {
            return Err(UrssafError::Unsupported);
        }
        if figures.values().copied().try_fold(Decimal::ZERO, Decimal::checked_add) != Some(revenue) {
            return Err(UrssafError::Inconsistent("turnover"));
        }
        if social.checked_add(training).and_then(|s| s.checked_add(tax)) != Some(amount) {
            return Err(UrssafError::Inconsistent("contributions"));
        }
        Ok(FilingPreview {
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

    use super::{UrssafError, UrssafFormat};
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
        let result = UrssafFormat::from_runs(&lines(text)).unwrap();
        let mut embedded = lines(text);
        embedded[7].push_str("\n900 ⁄");
        assert_eq!(
            UrssafFormat::from_runs(&embedded).unwrap_err(),
            UrssafError::Invalid {
                field: "text run",
                run: 8,
                column: 6
            }
        );
        assert_eq!(
            UrssafFormat::portal(&lines(&text.replace("86 ⁄", "invalid"))).unwrap_err(),
            UrssafError::Invalid {
                field: "balance",
                run: 30,
                column: 1
            }
        );
        assert_eq!(result.period, date!(2030 - 12 - 01));
        assert_eq!(result.filing_date, Some(date!(2031 - 01 - 07)));
        assert_eq!(result.figures["bic_services"], Decimal::from(350));
        assert_eq!(result.figures["bic_goods"], Decimal::from(450));
        assert_eq!(result.social_contributions, Some(Decimal::from(80)));
        assert_eq!(result.training, Some(Decimal::from(8)));
        assert_eq!(result.versement_liberatoire, None);
        assert_eq!(result.amount, Decimal::from(86));
        assert_eq!(
            UrssafFormat::portal(&lines(
                &text.replace("Cotisations et contributions", "Other Cotisations et contributions")
            ))
            .unwrap_err(),
            UrssafError::Missing("Cotisations et contributions")
        );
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
        let result = UrssafFormat::from_runs(&lines(text)).unwrap();
        for (invalid, expected) in [
            (
                text.replace("80 €", "oops €"),
                UrssafError::Invalid {
                    field: "balance",
                    run: 3,
                    column: 20,
                },
            ),
            (
                text.replace("3 €7 €", "x €7 €"),
                UrssafError::Invalid {
                    field: "training",
                    run: 3,
                    column: 28,
                },
            ),
            (
                text.replace("300 €", "confidential €"),
                UrssafError::Invalid {
                    field: "(BIC prestations)",
                    run: 5,
                    column: 1,
                },
            ),
            (text.replace("(BNC)", "(BNC) (BNC)"), UrssafError::Missing("(BNC)")),
            (text.replace("400", "401"), UrssafError::Inconsistent("turnover")),
            (text.replace("70 €", "71 €"), UrssafError::Inconsistent("contributions")),
        ] {
            let error = UrssafFormat::mobile(&lines(&invalid)).unwrap_err();
            assert_eq!(error, expected);
            assert!(!error.to_string().contains("confidential"));
        }
        assert_eq!(result.figures["bic_goods"], Decimal::from(400));
        assert_eq!(result.versement_liberatoire, Some(Decimal::from(7)));
        assert_eq!(result.filing_date, None);
        for invalid in [
            text.replace("400", "401"),
            text.replace("70 €", "71 €"),
            text.replace("(LMTC)\n0", "(LMTC)\n1"),
        ] {
            assert!(UrssafFormat::mobile(&lines(&invalid)).is_err());
        }
    }
}
