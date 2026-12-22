use rust_decimal::Decimal;
use time::{Date, Month};

use crate::{
    Error,
    Error::{Balance, Rejected, Totals, Unsupported},
    Movement, Source, Statement, StatementFormat,
    pdf::{Page, Pdf},
};

/// French Revolut Pro PDF statements in euros, with a French IBAN.
pub struct RevolutProFrEur;

impl StatementFormat for RevolutProFrEur {
    fn read(bytes: &[u8]) -> Result<Vec<Statement>, Error> {
        let pdf = Pdf::load(bytes)?;
        let mut pages = pdf.pages().enumerate();
        let mut statements = Vec::new();

        while let Some((index, page)) = pages.next() {
            let first = page?;
            let count = Self::pagination(&first, 1)?;
            let mut statement = Self::summary(&first, index + 1)?;

            statement.movements = Self::movements(&first, index + 1)?;

            for expected in 2..=count {
                let (number, page) = pages.next().ok_or(Unsupported)?;
                let page = page?;

                if Self::pagination(&page, expected)? != count {
                    return Err(Unsupported);
                }

                statement.movements.extend(Self::movements(&page, number + 1)?);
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

impl RevolutProFrEur {
    fn reconcile(statement: &Statement, page: usize) -> Result<(), Error> {
        let mut balance = statement.opening;
        let mut incoming = Decimal::ZERO;
        let mut outgoing = Decimal::ZERO;

        for movement in &statement.movements {
            if movement.date < statement.start || movement.date > statement.end {
                return Err(Rejected(movement.source));
            }

            balance += movement.amount;

            if balance != movement.balance {
                return Err(Balance(movement.source));
            }

            if movement.amount.is_sign_negative() {
                outgoing -= movement.amount;
            } else {
                incoming += movement.amount;

                // Credits are net of fees, but the summary counts the fee as an outflow.
                for detail in movement.description.lines().skip(1) {
                    if let Some(value) = detail.strip_prefix("Frais: ") {
                        let fee = Self::money(value)
                            .filter(|v| *v >= Decimal::ZERO)
                            .ok_or(Rejected(movement.source))?;

                        incoming += fee;
                        outgoing += fee;
                    }
                }
            }
        }

        if statement.start > statement.end
            || balance != statement.closing
            || incoming != statement.incoming
            || outgoing != statement.outgoing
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

        if year.len() != 4 || parts.next().is_some() {
            return None;
        }

        Date::from_calendar_date(year.parse().ok()?, month, day).ok()
    }

    fn movement(source: Source, cells: &[(i32, String)]) -> Option<Movement> {
        let [(43, date), (125, description), (column, amount), (480..=550, balance)] = cells else {
            return None;
        };
        let amount = Self::money(amount)?;

        if amount <= Decimal::ZERO {
            return None;
        }

        Some(Movement {
            source,
            date: Self::date(date)?,
            description: description.clone(),
            amount: match column {
                335 => -amount,
                417 => amount,
                _ => return None,
            },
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

    fn summary(layout: &Page, page: usize) -> Result<Statement, Error> {
        let iban = Self::iban(layout)?;

        let mut rows = layout.lines().map(|(_, cells)| cells);
        rows.find(|cells| matches!(cells, [(40, label), ..] if label == "Résumé du solde"))
            .ok_or(Unsupported)?;
        let pro = rows
            .find(|cells| matches!(cells, [(43, label), ..] if label == "Pro"))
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
        let total = rows.next().ok_or(Unsupported)?;

        if !matches!(total, [(43, label), ..] if label == "Total") || pro[1..] != total[1..] {
            return Err(Totals { page });
        }

        let (start, end) = rows
            .find_map(|cells| match cells {
                [(40, title)] => title.strip_prefix("Transactions Pro de ")?.split_once(" à "),
                _ => None,
            })
            .ok_or(Unsupported)?;

        Ok(Statement {
            iban,
            currency: "EUR",
            start: Self::date(start).ok_or(Unsupported)?,
            end: Self::date(end).ok_or(Unsupported)?,
            opening: Self::money(opening).ok_or(Unsupported)?,
            closing: Self::money(closing).ok_or(Unsupported)?,
            incoming: Self::money(incoming).ok_or(Unsupported)?,
            outgoing: Self::money(outgoing).ok_or(Unsupported)?,
            movements: Vec::new(),
        })
    }

    fn movements(layout: &Page, page: usize) -> Result<Vec<Movement>, Error> {
        let mut rows = layout.lines();
        let header = [
            (43, "Date"),
            (125, "Description"),
            (335, "Argent sortant"),
            (417, "Argent entrant"),
            (535, "Solde"),
        ];

        rows.find(|(_, cells)| cells.iter().map(|(x, text)| (*x, text.as_str())).eq(header))
            .ok_or(Unsupported)?;
        let mut movements: Vec<Movement> = Vec::new();

        for (y, cells) in rows {
            if y <= 120 {
                if cells.iter().any(|(x, text)| {
                    matches!(x, 43 | 125 | 335 | 417) || ((480..=550).contains(x) && Self::money(text).is_some())
                }) {
                    return Err(Unsupported);
                }

                continue;
            }

            let source = Source {
                page,
                row: movements.len() + 1,
            };

            if let [(125, detail)] | [(125, detail), (335 | 417, _)] = cells {
                let previous = movements.last_mut().ok_or(Rejected(source))?;
                previous.description.push('\n');
                previous.description.push_str(detail);

                if let Some((_, converted)) = cells.get(1) {
                    previous.description.push('\n');
                    previous.description.push_str(converted);
                }
            } else {
                movements.push(Self::movement(source, cells).ok_or(Rejected(source))?);
            }
        }

        Ok(movements)
    }
}

#[cfg(test)]
mod tests;
