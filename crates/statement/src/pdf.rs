use std::collections::BTreeMap;

use acebau_unit::DataSize;
use lopdf::{Document, LoadOptions, ObjectId, content::Content};

use crate::{Error, Error::Unsupported};

/// Limits for one PDF and the pages read from it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PdfOptions {
    /// Largest accepted file.
    pub max_file_size: DataSize,
    /// Maximum number of pages in the document.
    pub max_pages: usize,
    /// Maximum decompressed size of each page's content, font map or internal stream.
    pub max_decompressed_size: DataSize,
    /// Maximum number of font names on one page, including aliases.
    pub max_page_fonts: usize,
    /// Maximum size of the decoded text on one page, including whitespace.
    pub max_page_text_size: DataSize,
}

/// Up to 16 MiB and 1,000 pages per file, 1 MiB per decompression,
/// eight font names and 32 KiB of decoded text per page.
impl Default for PdfOptions {
    fn default() -> Self {
        Self {
            max_file_size: DataSize::from_mebibytes(16),
            max_pages: 1_000,
            max_decompressed_size: DataSize::from_mebibytes(1),
            max_page_fonts: 8,
            max_page_text_size: DataSize::from_kibibytes(32),
        }
    }
}

/// A PDF within the selected size and page limits.
pub struct Pdf {
    document: Document,
    page_ids: Vec<ObjectId>,
    max_decompressed_size: usize,
    max_page_fonts: usize,
    max_page_text_size: usize,
}

#[derive(Default)]
pub(crate) struct Page(BTreeMap<i32, Vec<Cell>>);

/// A horizontal position in whole PDF points and the text at that position.
#[derive(PartialEq, Eq)]
pub(crate) struct Cell(pub i32, pub String);

impl Pdf {
    /// Opens a PDF with the default size and page limits.
    /// The same errors apply as for [Self::load_with_options].
    pub fn load(bytes: &[u8]) -> Result<Self, Error> {
        Self::load_with_options(bytes, PdfOptions::default())
    }

    /// Opens a PDF within the selected limits. Returns [Error::Unsupported]
    /// if the document cannot be opened, exceeds a file limit or a page size
    /// limit cannot be expressed in whole bytes. Page limits apply when each page is read.
    pub fn load_with_options(bytes: &[u8], options: PdfOptions) -> Result<Self, Error> {
        if DataSize::from_bytes(bytes.len()) > options.max_file_size {
            return Err(Unsupported);
        }

        let whole_bytes = |size: DataSize| {
            let bytes = size.canonicalize().map_err(|_| Unsupported)?.value();

            if bytes != bytes.trunc() {
                return Err(Unsupported);
            }

            usize::try_from(bytes).map_err(|_| Unsupported)
        };

        let max_decompressed_size = whole_bytes(options.max_decompressed_size)?;
        let max_page_text_size = whole_bytes(options.max_page_text_size)?;

        let document = Document::load_mem_with_options(
            bytes,
            LoadOptions {
                strict: true,
                max_decompressed_size: Some(max_decompressed_size),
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

        Ok(Self {
            document,
            page_ids,
            max_decompressed_size,
            max_page_fonts: options.max_page_fonts,
            max_page_text_size,
        })
    }

    pub(crate) fn pages(&self) -> impl Iterator<Item = Result<Page, Error>> {
        self.page_ids.iter().map(|&id| self.page(id))
    }

    fn page(&self, id: ObjectId) -> Result<Page, Error> {
        let document = &self.document;
        let fonts = document.get_page_fonts(id)?;

        // Each alias can expand into a separate Unicode map, even for one shared font.
        if fonts.len() > self.max_page_fonts {
            return Err(Unsupported);
        }

        let encodings = fonts
            .into_iter()
            .map(|(name, font)| {
                font.get_font_encoding_with_limit(document, self.max_decompressed_size)
                    .map(|encoding| (name, encoding))
            })
            .collect::<Result<BTreeMap<_, _>, _>>()?;

        let bytes = document.get_page_content_with_limit(id, self.max_decompressed_size)?;
        let mut page = Page::default();
        let mut font = None;
        let mut position = None;
        let mut remaining = self.max_page_text_size;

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
                        page.0.entry(y).or_default().push(Cell(x, text.trim().to_owned()));
                    }
                }
                ("TJ" | "'" | "\"" | "Tj" | "Tm" | "Tf", _) => return Err(Unsupported),
                _ => {}
            }
        }

        for cells in page.0.values_mut() {
            cells.sort_by_key(|cell| cell.0);
        }

        Ok(page)
    }
}

impl Page {
    /// Lines from top to bottom and cells from left to right, in whole PDF points.
    pub(crate) fn lines(&self) -> impl Iterator<Item = (i32, &[Cell])> {
        self.0.iter().rev().map(|(&y, cells)| (y, cells.as_slice()))
    }
}

#[cfg(test)]
mod tests {
    use acebau_unit::{DataSize, Decimal};
    use lopdf::{Document, Object::Null, Stream, dictionary};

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
            ..defaults
        };

        assert_eq!(defaults.max_file_size, DataSize::from_mebibytes(16));
        assert_eq!(defaults.max_pages, 1_000);
        assert_eq!(defaults.max_decompressed_size, DataSize::from_bytes(1_048_576));
        assert_eq!(defaults.max_page_fonts, 8);
        assert_eq!(defaults.max_page_text_size, DataSize::from_bytes(32_768));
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

    #[test]
    fn enforces_each_page_limit_independently_and_accepts_the_exact_size() {
        let mut document = Document::with_version("1.7");
        let parent = document.new_object_id();
        let font = document.add_object(dictionary! {
            "Type" => "Font", "Subtype" => "Type1",
            "BaseFont" => "Helvetica", "Encoding" => "WinAnsiEncoding"
        });
        let content = b"BT /F1 9 Tf 1 0 0 1 43 400 Tm ( A ) Tj ET";
        let stream = document.add_object(Stream::new(dictionary! {}, content.to_vec()));

        let pages = (0..2)
            .map(|_| {
                document
                    .add_object(dictionary! {
                        "Type" => "Page", "Parent" => parent,
                        "Resources" => dictionary! { "Font" => dictionary! { "F1" => font, "F2" => font } },
                        "Contents" => stream
                    })
                    .into()
            })
            .collect::<Vec<_>>();

        document.objects.insert(
            parent,
            dictionary! { "Type" => "Pages", "Count" => 2, "Kids" => pages }.into(),
        );

        let root = document.add_object(dictionary! { "Type" => "Catalog", "Pages" => parent });
        let mut bytes = Vec::new();

        document.trailer.set("Root", root);
        document.save_to(&mut bytes).unwrap();

        let exact = PdfOptions {
            max_decompressed_size: DataSize::from_bytes(content.len()),
            max_page_fonts: 2,
            max_page_text_size: DataSize::from_bytes(3),
            ..PdfOptions::default()
        };
        let pdf = Pdf::load_with_options(&bytes, exact).unwrap();

        assert_eq!(pdf.pages().collect::<Result<Vec<_>, _>>().unwrap().len(), 2);

        for options in [
            PdfOptions {
                max_decompressed_size: DataSize::from_bytes(content.len() - 1),
                ..exact
            },
            PdfOptions {
                max_page_fonts: 1,
                ..exact
            },
            PdfOptions {
                max_page_text_size: DataSize::from_bytes(2),
                ..exact
            },
        ] {
            let pdf = Pdf::load_with_options(&bytes, options).unwrap();

            assert!(matches!(pdf.pages().next(), Some(Err(Unsupported))));
        }
    }

    #[test]
    fn rejects_unrepresentable_page_sizes() {
        for options in [
            PdfOptions {
                max_decompressed_size: DataSize::from_mebibytes(Decimal::MAX),
                ..PdfOptions::default()
            },
            PdfOptions {
                max_page_text_size: DataSize::from_bytes(Decimal::new(15, 1)),
                ..PdfOptions::default()
            },
        ] {
            assert!(matches!(Pdf::load_with_options(DOCUMENT, options), Err(Unsupported)));
        }
    }
}
