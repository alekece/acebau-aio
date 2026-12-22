use sqlx::FromRow;
use time::Date;

use crate::{Identity, Record, types::NonBlank};

/// The current entry in a book, with the original record identifier, invoice reference
/// and the date and reason of the latest correction, if any.
#[derive(FromRow)]
pub struct BookEntry<E: Identity> {
    #[sqlx(flatten)]
    pub record: Record<E>,
    pub invoice_reference: Option<NonBlank>,
    pub entry_id: i64,
    pub recorded_on: Date,
    pub reason: Option<NonBlank>,
}
