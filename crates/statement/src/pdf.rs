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

        let count = document
            .catalog()?
            .get_deref(b"Pages", &document)?
            .as_dict()?
            .get_deref(b"Count", &document)?
            .as_i64()?;

        let count = usize::try_from(count).map_err(|_| Unsupported)?;

        if count == 0 || count > options.max_pages {
            return Err(Unsupported);
        }

        // A broken page reference can disappear from the list of readable pages.
        let page_ids = document.page_iter().try_fold(Vec::new(), |mut ids, id| {
            if ids.len() == count {
                return Err(Unsupported);
            }

            ids.push(id);

            Ok(ids)
        })?;

        if page_ids.len() != count {
            return Err(Unsupported);
        }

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

        for operation in Content::decode_strict(&bytes)?.operations {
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
    use lopdf::{Document, Object::Null};

    use crate::{Error::Unsupported, Pdf, PdfOptions};

    const DOCUMENT: &[u8] = include_bytes!("../tests/fixtures/revolut_pro_fr_eur.pdf");

    #[test]
    fn rejects_a_missing_final_page() {
        let mut document = Document::load_mem(DOCUMENT).unwrap();

        let pages = document
            .catalog()
            .unwrap()
            .get(b"Pages")
            .unwrap()
            .as_reference()
            .unwrap();

        let kids = document
            .get_dictionary_mut(pages)
            .unwrap()
            .get_mut(b"Kids")
            .unwrap()
            .as_array_mut()
            .unwrap();

        *kids.last_mut().unwrap() = Null;

        let mut bytes = Vec::new();

        document.save_to(&mut bytes).unwrap();

        assert!(matches!(Pdf::load(&bytes), Err(Unsupported)));
    }

    #[test]
    fn rejects_unreadable_content_after_valid_text() {
        let mut document = Document::load_mem(DOCUMENT).unwrap();
        let first = document.page_iter().next().unwrap();

        document.add_page_contents(first, b"\n(unfinished".to_vec()).unwrap();

        let mut bytes = Vec::new();

        document.save_to(&mut bytes).unwrap();

        let pdf = Pdf::load(&bytes).unwrap();

        assert!(matches!(pdf.pages().next(), Some(Err(Unsupported))));
    }

    #[test]
    fn rejects_unreadable_files() {
        assert!(matches!(Pdf::load(b"not a PDF"), Err(Unsupported)));
    }

    #[test]
    fn applies_file_and_page_limits_to_the_whole_document() {
        let defaults = PdfOptions::default();
        let exact = PdfOptions {
            max_file_size: DataSize::from_bytes(DOCUMENT.len()),
            max_pages: 3,
        };

        assert_eq!(defaults.max_file_size, DataSize::from_mebibytes(16));
        assert_eq!(defaults.max_pages, 1_000);
        assert!(Pdf::load_with_options(DOCUMENT, exact).is_ok());

        for options in [
            PdfOptions {
                max_file_size: DataSize::from_bytes(DOCUMENT.len() - 1),
                ..defaults
            },
            PdfOptions {
                max_pages: 2,
                ..defaults
            },
        ] {
            assert!(matches!(Pdf::load_with_options(DOCUMENT, options), Err(Unsupported)));
        }
    }
}
