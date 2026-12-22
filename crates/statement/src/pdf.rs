use std::collections::BTreeMap;

use acebau_unit::DataSize;
use lopdf::{Document, LoadOptions, ObjectId, content::Content};

use crate::{Error, Error::Unsupported};

const MAX_DECOMPRESSED_BYTES: usize = 1024 * 1024;
const MAX_PAGE_FONTS: usize = 8;
const MAX_PAGE_TEXT_BYTES: usize = 32 * 1024;

/// Size and page limits for a single PDF.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PdfOptions {
    /// Largest accepted file.
    pub max_file_size: DataSize,
    /// Maximum number of pages in the document.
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

/// A PDF within the selected size and page limits.
pub struct Pdf {
    document: Document,
    page_ids: Vec<ObjectId>,
}

impl Pdf {
    /// Opens a PDF with the default size and page limits.
    /// The same errors apply as for [Self::load_with_options].
    pub fn load(bytes: &[u8]) -> Result<Self, Error> {
        Self::load_with_options(bytes, PdfOptions::default())
    }

    /// Opens a PDF within the selected limits. Returns [Error::Unsupported]
    /// if the document cannot be opened or exceeds either limit.
    pub fn load_with_options(bytes: &[u8], options: PdfOptions) -> Result<Self, Error> {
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

        let page_ids = document
            .page_iter()
            .enumerate()
            .map(|(index, id)| (index < options.max_pages).then_some(id).ok_or(Unsupported))
            .collect::<Result<_, _>>()?;

        Ok(Self { document, page_ids })
    }

    pub(crate) fn pages(&self) -> impl Iterator<Item = Result<Page, Error>> {
        self.page_ids.iter().map(|&id| Page::read(&self.document, id))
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

#[cfg(test)]
mod tests {
    use acebau_unit::DataSize;

    use crate::{Error::Unsupported, Pdf, PdfOptions};

    #[test]
    fn rejects_unreadable_files() {
        assert!(matches!(Pdf::load(b"not a PDF"), Err(Unsupported)));
    }

    #[test]
    fn applies_file_and_page_limits_to_the_whole_document() {
        let bytes = include_bytes!("../tests/fixtures/revolut_pro_fr_eur.pdf");
        let defaults = PdfOptions::default();
        let exact = PdfOptions {
            max_file_size: DataSize::from_bytes(bytes.len()),
            max_pages: 3,
        };

        assert_eq!(defaults.max_file_size, DataSize::from_mebibytes(16));
        assert_eq!(defaults.max_pages, 1_000);
        assert!(Pdf::load_with_options(bytes, exact).is_ok());

        for options in [
            PdfOptions {
                max_file_size: DataSize::from_bytes(bytes.len() - 1),
                ..defaults
            },
            PdfOptions {
                max_pages: 2,
                ..defaults
            },
        ] {
            assert!(matches!(Pdf::load_with_options(bytes, options), Err(Unsupported)));
        }
    }
}
