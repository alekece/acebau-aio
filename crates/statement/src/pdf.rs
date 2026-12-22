use std::collections::BTreeMap;

use acebau_unit::DataSize;
use lopdf::{Document, LoadOptions, ObjectId, content::Content};

use crate::{Error, Error::Unsupported};

const MAX_DECOMPRESSED_BYTES: usize = 1024 * 1024;
const MAX_PAGE_FONTS: usize = 8;
const MAX_PAGE_TEXT_BYTES: usize = 32 * 1024;

/// Limits for a single PDF, across all accounts in the statement.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PdfOptions {
    /// Largest accepted file.
    pub max_file_size: DataSize,
    /// Maximum number of pages across all sections.
    pub max_pages: usize,
}

/// Accepts files up to 16 MiB and 1,000 pages.
impl Default for PdfOptions {
    fn default() -> Self {
        Self {
            max_file_size: DataSize::from_mebibytes(16),
            max_pages: 1_000,
        }
    }
}

/// A PDF with individually positioned text runs.
pub(crate) struct Pdf {
    document: Document,
    max_pages: usize,
}

impl Pdf {
    pub(crate) fn load(bytes: &[u8], options: PdfOptions) -> Result<Self, Error> {
        if DataSize::from_bytes(bytes.len()) > options.max_file_size {
            return Err(Unsupported);
        }

        let document = Document::load_mem_with_options(
            bytes,
            LoadOptions {
                strict: true,
                max_decompressed_size: Some(MAX_DECOMPRESSED_BYTES),
                ..Default::default()
            },
        )?;

        Ok(Self {
            document,
            max_pages: options.max_pages,
        })
    }

    pub(crate) fn pages(&self) -> impl Iterator<Item = Result<Page, Error>> {
        self.document.page_iter().enumerate().map(|(index, id)| {
            if index >= self.max_pages {
                return Err(Unsupported);
            }

            Page::read(&self.document, id)
        })
    }
}

#[derive(Default)]
pub(crate) struct Page(BTreeMap<i32, Vec<(i32, String)>>);

impl Page {
    fn read(document: &Document, id: ObjectId) -> Result<Self, Error> {
        let fonts = document.get_page_fonts(id)?;

        // Each alias can expand into a separate Unicode map, even for one shared font.
        if fonts.len() > MAX_PAGE_FONTS {
            return Err(Unsupported);
        }

        let mut encodings = BTreeMap::new();

        for (name, font) in fonts {
            encodings.insert(
                name,
                font.get_font_encoding_with_limit(document, MAX_DECOMPRESSED_BYTES)?,
            );
        }

        let bytes = document.get_page_content_with_limit(id, MAX_DECOMPRESSED_BYTES)?;
        let mut page = Self::default();
        let mut font = None;
        let mut position = None;
        let mut remaining = MAX_PAGE_TEXT_BYTES;

        for operation in Content::decode(&bytes)?.operations {
            match (operation.operator.as_str(), operation.operands.as_slice()) {
                ("Tf", [name, _]) => font = encodings.get(name.as_name()?),
                ("Tm", [_, _, _, _, x, y]) => {
                    position = Some((x.as_float()?.round() as i32, y.as_float()?.round() as i32))
                }
                ("Tj", [value]) => {
                    let (x, y) = position.take().ok_or(Unsupported)?;
                    let text = Document::decode_text(font.ok_or(Unsupported)?, value.as_str()?)?;

                    remaining = remaining.checked_sub(text.len()).ok_or(Unsupported)?;

                    if !text.trim().is_empty() {
                        page.0.entry(y).or_default().push((x, text.trim().to_owned()));
                    }
                }
                ("TJ" | "'" | "\"" | "Tj" | "Tm" | "Tf", _) => return Err(Unsupported),
                _ => {}
            }
        }

        for cells in page.0.values_mut() {
            cells.sort_by_key(|(x, _)| *x);
        }

        Ok(page)
    }

    /// Lines from top to bottom and cells from left to right, in whole PDF points.
    pub(crate) fn lines(&self) -> impl Iterator<Item = (i32, &[(i32, String)])> {
        self.0.iter().rev().map(|(&y, cells)| (y, cells.as_slice()))
    }
}
