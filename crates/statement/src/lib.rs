//! Local, all-or-nothing bank statement previews.

mod error;
mod pdf;
mod statement;

pub use crate::{
    error::Error,
    pdf::{Pdf, PdfOptions},
    statement::{Movement, RevolutFormat, Source, Statement, StatementFormat},
};
