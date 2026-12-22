use rust_xlsxwriter::{
    Format, Workbook, XlsxError,
    XlsxError::{MaxStringLengthExceeded, RowColumnLimitError},
};

use super::{Book, BookError, BookFormat};

impl From<XlsxError> for BookError {
    fn from(error: XlsxError) -> Self {
        match error {
            MaxStringLengthExceeded | RowColumnLimitError => Self::FormatLimit,
            _ => Self::Generation,
        }
    }
}

pub struct Excel;

impl BookFormat for Excel {
    const EXTENSION: &'static str = "xlsx";
    const MEDIA_TYPE: &'static str = "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet";

    fn encode(book: Book<impl ExactSizeIterator<Item = Vec<String>>>) -> Result<Vec<u8>, BookError> {
        let mut workbook = Workbook::new();
        let sheet = workbook.add_worksheet();
        let bold = Format::new().set_bold();
        let total_row = book.rows.len() as u32 + 1;

        sheet
            .set_name(book.name)?
            .set_freeze_panes(1, 0)?
            .write_row_with_format(0, 0, book.headings, &bold)?;

        for (row, cells) in (1..).zip(book.rows) {
            sheet.write_row(row, 0, cells)?;
        }

        sheet.write_row_with_format(total_row, 0, book.totals, &bold)?.autofit();

        Ok(workbook.save_to_buffer()?)
    }
}
