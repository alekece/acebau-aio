//! Local, all-or-nothing previews of French Revolut Pro EUR statements.

mod page;

use lopdf::{Document, LoadOptions};
use rust_decimal::Decimal;
use time::{Date, Month};

use crate::{
    Error::*,
    page::{Page, STREAM_LIMIT},
};

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    #[error("unsupported or incomplete Revolut Pro PDF")]
    Unsupported,
    #[error("rejected transaction at {0:?}")]
    Rejected(Source),
    #[error("inconsistent running balance at {0:?}")]
    Balance(Source),
    #[error("inconsistent statement totals for the section starting on page {page}")]
    Totals { page: usize },
}

impl From<lopdf::Error> for Error {
    fn from(_: lopdf::Error) -> Self {
        Unsupported
    }
}

/// One-based physical PDF page and transaction row on that page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Source {
    pub page: usize,
    pub row: usize,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Movement {
    pub source: Source,
    pub date: Date,
    pub description: String,
    /// Credits are positive and debits negative.
    pub amount: Decimal,
    pub balance: Decimal,
}

impl Movement {
    fn read(source: Source, cells: &[(i32, String)]) -> Option<Self> {
        let [(43, date), (125, description), (column, amount), (480..=550, balance)] = cells else {
            return None;
        };
        let amount = Statement::money(amount)?;

        if amount <= Decimal::ZERO {
            return None;
        }

        Some(Self {
            source,
            date: Statement::date(date)?,
            description: description.clone(),
            amount: match column {
                335 => -amount,
                417 => amount,
                _ => return None,
            },
            balance: Statement::money(balance)?,
        })
    }
}

/// A separately paginated section of a statement PDF.
#[derive(Debug, PartialEq, Eq)]
pub struct Statement {
    pub iban: String,
    pub currency: &'static str,
    pub start: Date,
    pub end: Date,
    pub opening: Decimal,
    pub closing: Decimal,
    pub incoming: Decimal,
    pub outgoing: Decimal,
    pub movements: Vec<Movement>,
}

impl Statement {
    /// Reads every section in file order. Returns the first rejected row, balance
    /// discrepancy or totals mismatch. Other layouts and incomplete PDFs are unsupported.
    pub fn read_revolut_pro(bytes: &[u8]) -> Result<Vec<Self>, Error> {
        if bytes.len() > 16 * 1024 * 1024 {
            return Err(Unsupported);
        }

        let document = Document::load_mem_with_options(
            bytes,
            LoadOptions {
                strict: true,
                max_decompressed_size: Some(STREAM_LIMIT),
                ..Default::default()
            },
        )?;
        let mut pages = document.page_iter().enumerate();
        let mut statements = Vec::new();

        while let Some((index, id)) = pages.next() {
            let first = Page::read(&document, id)?;
            let count = first.pagination(1)?;

            if count > 1000 - index {
                return Err(Unsupported);
            }

            let mut statement = first.summary(index + 1)?;

            statement.movements = first.movements(index + 1)?;

            for expected in 2..=count {
                let (number, id) = pages.next().ok_or(Unsupported)?;
                let page = Page::read(&document, id)?;

                if page.pagination(expected)? != count {
                    return Err(Unsupported);
                }

                statement.movements.extend(page.movements(number + 1)?);
            }

            statement.reconcile(index + 1)?;
            statements.push(statement);
        }

        if statements.is_empty() {
            return Err(Unsupported);
        }

        Ok(statements)
    }

    fn reconcile(&self, page: usize) -> Result<(), Error> {
        let mut balance = self.opening;
        let mut incoming = Decimal::ZERO;
        let mut outgoing = Decimal::ZERO;

        for movement in &self.movements {
            if movement.date < self.start || movement.date > self.end {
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

        if self.start > self.end || balance != self.closing || incoming != self.incoming || outgoing != self.outgoing {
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
}

#[cfg(test)]
mod revolut_pro;
