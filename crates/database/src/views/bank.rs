//! Statement history by account and currency.

use std::collections::HashSet;

use acebau_financial::statement::{CurrencyCode, Error as StatementError, Iban, Movement, Statement, StatementFormat};
use acebau_unit::Decimal;
use sqlx::FromRow;
use time::Date;

use crate::{
    Connection, Error, Executor, IsolationLevel, Transaction, View,
    models::{DocumentPurpose, File, FileId, FinancialDocument},
};

/// One confirmed statement account and currency, including accounts with no movements.
#[derive(Debug, FromRow)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct BankAccountSummary {
    pub bank_name: Option<String>,
    pub bic: Option<String>,
    #[sqlx(try_from = "String")]
    pub iban: Iban,
    #[sqlx(try_from = "String")]
    pub currency: CurrencyCode,
    /// All recorded movements for this account and currency, across every confirmed period.
    #[cfg_attr(feature = "utoipa", schema(minimum = 0))]
    pub movement_count: i64,
}

impl<C: Connection> View<BankAccountSummary> for C {
    type Filter = ();

    async fn find(&mut self, (): ()) -> Result<Vec<BankAccountSummary>, Error> {
        Ok(sqlx::query_as(
            "SELECT account.*, count(movement.id) AS movement_count
             FROM (SELECT DISTINCT ON (iban, currency) iban, currency, bank_name, bic
                   FROM bank_statements
                   ORDER BY iban, currency, bic IS NULL, end_date DESC, file_id DESC) account
             LEFT JOIN bank_movements movement USING (iban, currency)
             GROUP BY account.iban, account.currency, account.bank_name, account.bic
             ORDER BY account.iban, account.currency",
        )
        .fetch_all(self.executor())
        .await?)
    }
}

/// A calendar month of observed activity for an account or a whole currency.
/// Consolidation removes reserve transfers from flows, never from a statement balance.
#[derive(Debug, FromRow)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct BankCashflow {
    /// Absent for the total across accounts.
    pub iban: Option<String>,
    #[sqlx(try_from = "String")]
    pub currency: CurrencyCode,
    pub period: Date,
    /// Last date covered for every account included in the balance.
    pub through: Date,
    #[cfg_attr(feature = "utoipa", schema(value_type = String))]
    pub incoming: Decimal,
    #[cfg_attr(feature = "utoipa", schema(value_type = String))]
    pub outgoing: Decimal,
    #[cfg_attr(feature = "utoipa", schema(value_type = String))]
    pub balance: Decimal,
    /// Difference from the previous close, absent if any statement history is missing.
    #[cfg_attr(feature = "utoipa", schema(value_type = Option<String>))]
    pub change: Option<Decimal>,
}

impl<C: Connection> View<BankCashflow> for C {
    type Filter = ();

    async fn find(&mut self, (): ()) -> Result<Vec<BankCashflow>, Error> {
        Ok(sqlx::query_as(include_str!("../../sql/bank_cashflow.sql"))
            .fetch_all(self.executor())
            .await?)
    }
}

/// One reconciled PDF, including every account in the document.
pub struct BankImport {
    sections: Vec<Statement>,
    digest: Vec<u8>,
}

/// Whether the upload needs to be retained or its contents are already in the library.
pub enum ConfirmedStatement {
    New(FileId),
    Existing(FileId),
}

/// The complete import or the periods that prevent its confirmation.
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct StatementPreview {
    sections: Vec<AccountPreview>,
    /// Absent when a period disagrees with recorded history.
    confirmation: Option<String>,
    /// The original when the same PDF was already confirmed.
    original: Option<FileId>,
}

/// A statement and the history it would overlap.
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct AccountPreview {
    statement: Statement,
    overlaps: Vec<Overlap>,
}

/// Rows in a matching period have already been counted. A disagreement blocks the entire file.
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct Overlap {
    file_id: FileId,
    start: Date,
    end: Date,
    agrees: bool,
}

#[derive(Default, Clone)]
struct AccountFilter {
    iban: Option<Iban>,
    currency: Option<CurrencyCode>,
    start: Option<Date>,
    end: Option<Date>,
}

#[derive(FromRow, Debug, Eq, PartialEq)]
struct Period {
    file_id: FileId,
    content_hash: Vec<u8>,
    start_date: Date,
    end_date: Date,
    opening: Decimal,
    closing: Decimal,
}

impl<C: Connection> View<Period> for C {
    type Filter = AccountFilter;

    async fn find(&mut self, filter: AccountFilter) -> Result<Vec<Period>, Error> {
        Ok(sqlx::query_as(
            "SELECT s.*, f.content_hash FROM bank_statements s JOIN files f ON f.id = s.file_id
             WHERE ($1::text IS NULL OR iban = $1) AND ($2::text IS NULL OR currency = $2)
               AND ($3::date IS NULL OR end_date >= $3) AND ($4::date IS NULL OR start_date <= $4)
             ORDER BY file_id, iban, currency",
        )
        .bind(filter.iban.as_ref().map(Iban::as_str))
        .bind(filter.currency.as_ref().map(CurrencyCode::as_str))
        .bind(filter.start)
        .bind(filter.end)
        .fetch_all(self.executor())
        .await?)
    }
}

#[derive(FromRow, Debug, Eq, PartialEq)]
struct Entry {
    booked_on: Date,
    description: String,
    amount: Decimal,
    fee: Option<Decimal>,
    balance: Decimal,
}

impl<C: Connection> View<Entry> for C {
    type Filter = AccountFilter;

    async fn find(&mut self, filter: AccountFilter) -> Result<Vec<Entry>, Error> {
        Ok(sqlx::query_as(
            "SELECT * FROM bank_movements
             WHERE ($1::text IS NULL OR iban = $1) AND ($2::text IS NULL OR currency = $2)
               AND ($3::date IS NULL OR booked_on >= $3) AND ($4::date IS NULL OR booked_on <= $4)
             ORDER BY iban, currency, booked_on, position",
        )
        .bind(filter.iban.as_ref().map(Iban::as_str))
        .bind(filter.currency.as_ref().map(CurrencyCode::as_str))
        .bind(filter.start)
        .bind(filter.end)
        .fetch_all(self.executor())
        .await?)
    }
}

impl PartialEq<Movement> for Entry {
    fn eq(&self, movement: &Movement) -> bool {
        self.booked_on == movement.date
            && self.description == movement.description
            && self.amount == movement.amount
            && self.fee == movement.fee
            && self.balance == movement.balance
    }
}

impl Period {
    fn compare(&self, statement: &Statement, entries: &[Entry]) -> Option<Overlap> {
        let start = self.start_date.max(statement.start);
        let end = self.end_date.min(statement.end);

        let agrees = if start <= end {
            let previous = entries
                .iter()
                .filter(|e| (self.start_date..=self.end_date).contains(&e.booked_on));

            let existing = previous
                .clone()
                .rfind(|e| e.booked_on < start)
                .map_or(self.opening, |e| e.balance);

            let proposed = statement
                .movements
                .iter()
                .rfind(|m| m.date < start)
                .map_or(statement.opening, |m| m.balance);

            let dates = start..=end;

            existing == proposed
                && previous
                    .filter(|e| dates.contains(&e.booked_on))
                    .eq(statement.movements.iter().filter(|m| dates.contains(&m.date)))
        } else {
            let mismatch = (self.end_date.next_day() == Some(statement.start) && self.closing != statement.opening)
                || (statement.end.next_day() == Some(self.start_date) && statement.closing != self.opening);

            if !mismatch {
                return None;
            }

            false
        };

        Some(Overlap {
            file_id: self.file_id,
            start: self.start_date,
            end: self.end_date,
            agrees,
        })
    }
}

impl BankImport {
    /// Reads every account or rejects the whole document at the first unreadable or inconsistent row or section.
    pub fn parse<F: StatementFormat>(document: &F::Document, digest: Vec<u8>) -> Result<Self, StatementError> {
        let sections = F::parse(document)?;
        let mut accounts = HashSet::new();

        for section in &sections {
            if !accounts.insert((section.iban, &section.currency)) {
                return Err(StatementError::Unsupported);
            }

            for pair in section.movements.windows(2) {
                if pair[0].date > pair[1].date {
                    return Err(StatementError::Rejected(pair[1].source));
                }
            }
        }

        Ok(Self { sections, digest })
    }

    /// Compares the complete document with one snapshot of recorded history.
    pub async fn preview(self, database: &mut impl Connection) -> Result<StatementPreview, Error> {
        let mut transaction = database.begin_with(IsolationLevel::RepeatableRead).await?;
        let mut sections = Vec::new();
        let mut original = None;
        let mut token: String = self.digest.iter().map(|byte| format!("{byte:02x}")).collect();

        for statement in self.sections {
            let mut account = AccountFilter {
                iban: Some(statement.iban),
                currency: Some(statement.currency.clone()),
                start: statement.start.previous_day(),
                end: statement.end.next_day(),
            };

            let periods = transaction.view::<Period>().find(account.clone()).await?;

            account.start = periods.iter().map(|p| p.start_date).min();
            account.end = Some(statement.end);

            let entries = if periods.is_empty() {
                Vec::new()
            } else {
                transaction.view::<Entry>().find(account).await?
            };

            let mut overlaps = Vec::new();

            for period in periods {
                if period.content_hash == self.digest {
                    original = Some(period.file_id);
                }

                if let Some(overlap) = period.compare(&statement, &entries) {
                    token.push_str(&format!("-{}", period.file_id.0));
                    overlaps.push(overlap);
                }
            }

            sections.push(AccountPreview { statement, overlaps });
        }

        transaction.commit().await?;

        let confirmation = sections
            .iter()
            .flat_map(|s| &s.overlaps)
            .all(|o| o.agrees)
            .then_some(token);

        Ok(StatementPreview {
            sections,
            confirmation,
            original,
        })
    }

    /// Retains the original and every new movement together. A replay returns the original file.
    /// Fails for a changed preview, a discrepancy, or a failure to retain any part of the import.
    pub async fn confirm(
        self,
        database: &mut impl Connection,
        confirmation: &str,
        file: File,
        header: &[u8],
    ) -> Result<ConfirmedStatement, Error> {
        if file.content_hash.as_ref() != Some(&self.digest) {
            return Err(Error::InvalidValue("statement original does not match".into()));
        }

        let mut transaction = database.begin_with(IsolationLevel::Serializable).await?;
        let preview = self.preview(&mut transaction).await?;

        if preview.confirmation.as_deref() != Some(confirmation) {
            return Err(Error::InvalidValue("statement confirmation does not match".into()));
        }

        if let Some(file_id) = preview.original {
            return Ok(ConfirmedStatement::Existing(file_id));
        }

        let record_id = sqlx::query_scalar("SELECT nextval('bank_statement_ids')")
            .fetch_one(transaction.executor())
            .await?;

        let document = FinancialDocument {
            purpose: DocumentPurpose::BankStatement,
            record_id,
        };

        let file = transaction
            .repository::<File>()
            .insert_document(document, file, header)
            .await?;

        for section in preview.sections {
            section.record(&mut transaction, file.id).await?;
        }

        transaction.commit().await?;

        Ok(ConfirmedStatement::New(file.id))
    }
}

impl AccountPreview {
    async fn record(self, transaction: &mut Transaction<'_>, file_id: FileId) -> Result<(), Error> {
        let statement = self.statement;

        sqlx::query(
            "INSERT INTO bank_statements (file_id, iban, currency, start_date, end_date, opening, closing, bank_name, bic)
            VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9)",
        )
        .bind(file_id)
        .bind(statement.iban.as_str())
        .bind(statement.currency.as_str())
        .bind(statement.start)
        .bind(statement.end)
        .bind(statement.opening)
        .bind(statement.closing)
        .bind(statement.bank_name)
        .bind(statement.bic)
        .execute(transaction.executor())
        .await?;

        for day in statement.movements.chunk_by(|a, b| a.date == b.date) {
            if self.overlaps.iter().any(|o| (o.start..=o.end).contains(&day[0].date)) {
                continue;
            }

            for (index, movement) in day.iter().enumerate() {
                sqlx::query(
                    "INSERT INTO bank_movements
                    (file_id, page, row_number, iban, currency, booked_on, position, description, amount, fee, balance)
                    VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11)",
                )
                .bind(file_id)
                .bind(movement.source.page as i32)
                .bind(movement.source.row as i32)
                .bind(statement.iban.as_str())
                .bind(statement.currency.as_str())
                .bind(movement.date)
                .bind(index as i32 + 1)
                .bind(&movement.description)
                .bind(movement.amount)
                .bind(movement.fee)
                .bind(movement.balance)
                .execute(transaction.executor())
                .await?;
            }
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use acebau_financial::{pdf::Pdf, statement::RevolutFormat};
    use sqlx::PgPool;

    use super::*;
    use crate::{
        Database,
        testing::{assert_view_contract, file},
    };

    const MONTH: &[u8] = include_bytes!("../../../financial/tests/fixtures/revolut_pro_fr_eur.pdf");

    #[test]
    fn bank_import_rejects_repeated_sections_for_one_account() {
        struct Repeated;

        impl StatementFormat for Repeated {
            type Document = Pdf;

            fn parse(document: &Pdf) -> Result<Vec<Statement>, StatementError> {
                let mut sections = RevolutFormat::parse(document)?;

                sections.extend(RevolutFormat::parse(document)?);

                Ok(sections)
            }
        }

        let pdf = Pdf::load(MONTH).unwrap();

        assert!(matches!(
            BankImport::parse::<Repeated>(&pdf, vec![1; 32]),
            Err(StatementError::Unsupported)
        ));
    }

    #[test]
    fn bank_import_rejects_movements_out_of_date_order() {
        struct Reversed;

        impl StatementFormat for Reversed {
            type Document = Pdf;

            fn parse(document: &Pdf) -> Result<Vec<Statement>, StatementError> {
                let mut sections = RevolutFormat::parse(document)?;

                sections[0].movements.reverse();

                Ok(sections)
            }
        }

        let pdf = Pdf::load(MONTH).unwrap();
        let sections = RevolutFormat::parse(&pdf).unwrap();
        let movements = &sections[0].movements;
        let earlier = movements
            .iter()
            .rposition(|m| m.date < movements[movements.len() - 1].date)
            .unwrap();

        assert!(matches!(
            BankImport::parse::<Reversed>(&pdf, vec![1; 32]),
            Err(StatementError::Rejected(source)) if source == movements[earlier].source
        ));
    }

    #[test]
    fn an_adjacent_period_overlaps_only_when_its_balance_does_not_chain() {
        let date = |day| Date::from_calendar_date(2030, time::Month::February, day).unwrap();

        let period = Period {
            file_id: FileId(7),
            content_hash: vec![1; 32],
            start_date: date(2),
            end_date: date(2),
            opening: Decimal::from(370),
            closing: Decimal::from(345),
        };

        let statement = |day, opening: i64, closing: i64| Statement {
            bank_name: "Orbit".into(),
            bic: None,
            iban: Iban::try_from("FR4900000000000000000000001".to_owned()).unwrap(),
            currency: CurrencyCode::EUR,
            start: date(day),
            end: date(day),
            opening: Decimal::from(opening),
            closing: Decimal::from(closing),
            incoming: Decimal::ZERO,
            outgoing: Decimal::ZERO,
            movements: Vec::new(),
        };

        let agrees = |statement| period.compare(&statement, &[]).map(|overlap| overlap.agrees);

        assert_eq!(
            agrees(statement(3, 345, 345)),
            None,
            "the next day opens at the closing"
        );
        assert_eq!(
            agrees(statement(3, 344, 344)),
            Some(false),
            "the next day opens elsewhere"
        );
        assert_eq!(
            agrees(statement(1, 370, 370)),
            None,
            "the previous day closes at the opening"
        );
        assert_eq!(
            agrees(statement(1, 371, 371)),
            Some(false),
            "the previous day closes elsewhere"
        );
        assert_eq!(agrees(statement(4, 1, 1)), None, "a later day is not adjacent");
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn bank_history_respects_the_account_filter(pool: PgPool) {
        let pdf = Pdf::load(MONTH).unwrap();
        let import = || BankImport::parse::<RevolutFormat>(&pdf, vec![1; 32]).unwrap();
        let mut database = Database::from(pool);
        let preview = import().preview(&mut database).await.unwrap();
        let mut original = file("month.pdf");

        original.content_hash = Some(vec![1; 32]);
        import()
            .confirm(&mut database, &preview.confirmation.unwrap(), original, b"%PDF-")
            .await
            .unwrap();

        let filter = AccountFilter {
            iban: Some(preview.sections[0].statement.iban),
            currency: Some(CurrencyCode::EUR),
            ..Default::default()
        };

        let periods = database.view::<Period>().fetch_all().await.unwrap();
        let entries = database.view::<Entry>().fetch_all().await.unwrap();

        assert_eq!(periods.len(), 2);
        assert_eq!(periods[1].closing, Decimal::from(542));
        assert_eq!(entries.len(), 18);
        assert_eq!(entries[4].amount, Decimal::from(120));
        assert_eq!(entries[7].description, "Encaissement");
        assert_view_contract(&mut database, &periods, filter.clone(), &periods[1..]).await;
        assert_view_contract(&mut database, &entries, filter, &entries[4..]).await;
    }
}
