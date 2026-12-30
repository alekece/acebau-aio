//! Bounded extraction of positioned text from PDF documents.

use std::{collections::BTreeMap, slice::from_ref};

use acebau_unit::DataSize;
use lopdf::{Document, Error as LopdfError, LoadOptions, Object, ObjectId, content::Content, decode_text_string};
use thiserror::Error;

/// A document or page is unreadable, exceeds a limit or uses unsupported text positioning.
#[derive(Debug, PartialEq, Eq, Error)]
#[error("unsupported or incomplete PDF")]
pub struct PdfError;

impl From<LopdfError> for PdfError {
    fn from(_: LopdfError) -> Self {
        Self
    }
}

/// How the document positions text on a page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layout {
    /// Each string starts at an absolute position, with the origin at the bottom left.
    Absolute,
    /// Each text object holds one horizontal run of glyphs, with the origin at the top left.
    Horizontal,
    /// One string or glyph array per text object, offset from the bottom left.
    Offset,
}

/// How a return separates its fields in the content stream.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum FormLayout {
    JoinedGlyphs,
    SeparateFields,
}

#[derive(Default)]
enum Offset {
    #[default]
    Outside,
    Started,
    Positioned(i32, i32),
    Shown,
}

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

/// Text grouped by baseline in reading order.
#[derive(Default)]
pub struct Page(BTreeMap<i32, Vec<Cell>>);

/// A horizontal position in whole PDF points and the text at that position.
#[derive(PartialEq, Eq)]
pub struct Cell(pub i32, pub String);

impl Pdf {
    /// Opens a PDF with the default size and page limits.
    /// The same errors apply as for [Self::load_with_options].
    pub fn load(bytes: &[u8]) -> Result<Self, PdfError> {
        Self::load_with_options(bytes, PdfOptions::default())
    }

    /// Opens a PDF within the selected limits. Returns [PdfError]
    /// if the document cannot be opened, exceeds a file limit or a page size
    /// limit cannot be expressed in whole bytes. Page limits apply when each page is read.
    pub fn load_with_options(bytes: &[u8], options: PdfOptions) -> Result<Self, PdfError> {
        if DataSize::from_bytes(bytes.len()) > options.max_file_size {
            return Err(PdfError);
        }

        let whole_bytes = |size: DataSize| {
            let bytes = size.canonicalize().map_err(|_| PdfError)?.value();

            if bytes != bytes.trunc() {
                return Err(PdfError);
            }

            usize::try_from(bytes).map_err(|_| PdfError)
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

        let count = usize::try_from(count).map_err(|_| PdfError)?;

        if count == 0 || count > options.max_pages {
            return Err(PdfError);
        }

        // A broken page reference can disappear from the list of readable pages.
        let page_ids = document.page_iter().try_fold(Vec::new(), |mut ids, id| {
            if ids.len() == count {
                return Err(PdfError);
            }

            ids.push(id);

            Ok(ids)
        })?;

        if page_ids.len() != count {
            return Err(PdfError);
        }

        Ok(Self {
            document,
            page_ids,
            max_decompressed_size,
            max_page_fonts: options.max_page_fonts,
            max_page_text_size,
        })
    }

    /// The creator and producer names declared by the document, when available.
    pub fn applications(&self) -> impl Iterator<Item = String> {
        let doc = &self.document;
        let info = doc.trailer.get_deref(b"Info", doc).and_then(|obj| obj.as_dict()).ok();

        [b"Creator".as_slice(), b"Producer"]
            .into_iter()
            .filter_map(move |key| decode_text_string(info?.get_deref(key, doc).ok()?).ok())
    }

    /// Reads pages in document order. An unreadable page, unsupported text
    /// position or exceeded page limit yields [PdfError].
    pub fn pages(&self, layout: Layout) -> impl ExactSizeIterator<Item = Result<Page, PdfError>> {
        self.page_ids.iter().map(move |&id| self.page(id, layout))
    }

    fn fonts(&self, id: ObjectId) -> Result<BTreeMap<Vec<u8>, lopdf::Encoding<'_>>, PdfError> {
        let document = &self.document;
        let fonts = document.get_page_fonts(id)?;

        // Each alias can expand into a separate Unicode map, even for one shared font.
        if fonts.len() > self.max_page_fonts {
            return Err(PdfError);
        }

        Ok(fonts
            .into_iter()
            .map(|(name, font)| {
                font.get_font_encoding_with_limit(document, self.max_decompressed_size)
                    .map(|encoding| (name, encoding))
            })
            .collect::<Result<_, _>>()?)
    }

    pub(crate) fn page_count(&self) -> usize {
        self.page_ids.len()
    }

    /// The form's reading order is the content stream order. Printed forms split
    /// words into positioned glyphs, while electronic returns use one run per field.
    pub(crate) fn form_text(&self, layout: FormLayout) -> Result<Vec<String>, PdfError> {
        let mut lines = Vec::new();
        for &id in &self.page_ids {
            let fonts = self.fonts(id)?;
            let bytes = self
                .document
                .get_page_content_with_limit(id, self.max_decompressed_size)?;
            let mut font = None;
            let mut text = String::new();
            let mut remaining = self.max_page_text_size;
            for op in Content::decode_strict(&bytes)?.operations {
                let parts = match (op.operator.as_str(), op.operands.as_slice()) {
                    ("Tf", [name, _]) => {
                        font = fonts.get(name.as_name()?);
                        continue;
                    }
                    ("Tj" | "'", [value]) => {
                        value.as_str()?;
                        from_ref(value)
                    }
                    ("TJ", [array]) => array.as_array()?.as_slice(),
                    ("ET", []) => &[],
                    ("Tj" | "TJ" | "'" | "\"" | "Tf", _) => return Err(PdfError),
                    _ => continue,
                };
                for part in parts {
                    if matches!(part, Object::Integer(_) | Object::Real(_)) {
                        continue;
                    }
                    let value = Document::decode_text(font.ok_or(PdfError)?, part.as_str()?)?;
                    remaining = remaining.checked_sub(value.len()).ok_or(PdfError)?;
                    text.push_str(&value);
                }
                if layout == FormLayout::SeparateFields || op.operator == "ET" {
                    if !text.trim().is_empty() {
                        lines.push(text.trim().to_owned());
                    }
                    text.clear();
                }
            }
            if !text.is_empty() {
                return Err(PdfError);
            }
        }
        Ok(lines)
    }

    fn page(&self, id: ObjectId, layout: Layout) -> Result<Page, PdfError> {
        let document = &self.document;
        let encodings = self.fonts(id)?;

        let bytes = document.get_page_content_with_limit(id, self.max_decompressed_size)?;
        let mut page = Page::default();
        let mut font = None;
        let mut position = None;
        let mut run = String::new();
        let mut offset = Offset::Outside;
        let mut remaining = self.max_page_text_size;

        for operation in Content::decode_strict(&bytes)?.operations {
            match (operation.operator.as_str(), operation.operands.as_slice()) {
                ("Tf", [name, _]) => font = encodings.get(name.as_name()?),
                ("BT", []) if layout == Layout::Offset && matches!(offset, Offset::Outside) => {
                    offset = Offset::Started;
                }
                ("Td", [x, y]) if matches!(offset, Offset::Started) => {
                    offset = Offset::Positioned(x.as_float()?.round() as i32, y.as_float()?.round() as i32);
                }
                (operator @ ("TJ" | "Tj"), [text]) if layout == Layout::Offset => {
                    let Offset::Positioned(x, y) = offset else {
                        return Err(PdfError);
                    };

                    let parts = if operator == "TJ" {
                        text.as_array()?.as_slice()
                    } else {
                        text.as_str()?;

                        from_ref(text)
                    };

                    for part in parts {
                        if matches!(part, Object::Integer(_) | Object::Real(_)) {
                            continue;
                        }

                        let text = Document::decode_text(font.ok_or(PdfError)?, part.as_str()?)?;

                        remaining = remaining.checked_sub(text.len()).ok_or(PdfError)?;
                        run.push_str(&text);
                    }

                    page.insert(x, y, &run);
                    run.clear();
                    offset = Offset::Shown;
                }
                ("ET", []) if matches!(offset, Offset::Started | Offset::Shown) => offset = Offset::Outside,
                ("BT" | "ET" | "Td" | "TD" | "T*" | "Tm", _) if layout == Layout::Offset => return Err(PdfError),
                ("Tm", [a, b, c, d, x, y]) => {
                    let x = x.as_float()?.round() as i32;
                    let y = y.as_float()?.round() as i32;

                    if layout == Layout::Horizontal {
                        if !run.is_empty()
                            || [a.as_float()?, b.as_float()?, c.as_float()?, d.as_float()?] != [1., 0., 0., -1.]
                        {
                            return Err(PdfError);
                        }

                        position = Some((x, y.checked_neg().ok_or(PdfError)?));
                    } else {
                        position = Some((x, y));
                    }
                }
                ("Td", [x, y]) if layout == Layout::Horizontal && x.as_float()? >= 0. && y.as_float()? == 0. => {}
                ("Td" | "TD" | "T*", _) if layout == Layout::Horizontal => return Err(PdfError),
                ("Tj", [value]) => {
                    let (x, y) = position.ok_or(PdfError)?;
                    let text = Document::decode_text(font.ok_or(PdfError)?, value.as_str()?)?;

                    remaining = remaining.checked_sub(text.len()).ok_or(PdfError)?;

                    match layout {
                        Layout::Absolute => {
                            position = None;
                            page.insert(x, y, &text);
                        }
                        Layout::Horizontal => run.push_str(&text),
                        Layout::Offset => return Err(PdfError),
                    }
                }
                ("ET", []) if layout == Layout::Horizontal => {
                    if let Some((x, y)) = position.take() {
                        page.insert(x, y, &run);
                        run.clear();
                    }
                }
                ("TJ" | "'" | "\"" | "Tj" | "Tm" | "Tf", _) => return Err(PdfError),
                _ => {}
            }
        }

        if !matches!(offset, Offset::Outside) || !run.is_empty() {
            return Err(PdfError);
        }

        for cells in page.0.values_mut() {
            cells.sort_by_key(|cell| cell.0);
        }

        Ok(page)
    }
}

impl Page {
    fn insert(&mut self, x: i32, y: i32, text: &str) {
        if !text.trim().is_empty() {
            self.0.entry(y).or_default().push(Cell(x, text.trim().to_owned()));
        }
    }

    /// Lines from top to bottom and cells from left to right, in whole PDF points.
    pub fn lines(&self) -> impl Iterator<Item = (i32, &[Cell])> {
        self.0.iter().rev().map(|(&y, cells)| (y, cells.as_slice()))
    }
}

#[cfg(test)]
mod tests {
    use acebau_unit::{DataSize, Decimal};
    use lopdf::{Document, Object::Null, Stream, dictionary};

    use super::{FormLayout, Layout, Pdf, PdfError, PdfOptions};

    const CONTENT: &[u8] = b"BT /F1 9 Tf 1 0 0 1 43 400 Tm ( A ) Tj ET";

    fn sample_pdf() -> Vec<u8> {
        let mut document = Document::with_version("1.7");
        let parent = document.new_object_id();
        let font = document.add_object(dictionary! {
            "Type" => "Font", "Subtype" => "Type1",
            "BaseFont" => "Helvetica", "Encoding" => "WinAnsiEncoding"
        });
        let stream = document.add_object(Stream::new(dictionary! {}, CONTENT.to_vec()));

        let pages = (0..3)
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
            dictionary! { "Type" => "Pages", "Count" => 3, "Kids" => pages }.into(),
        );

        let root = document.add_object(dictionary! { "Type" => "Catalog", "Pages" => parent });
        let mut bytes = Vec::new();

        document.trailer.set("Root", root);
        document.save_to(&mut bytes).unwrap();

        bytes
    }

    fn document(content: &[u8]) -> Pdf {
        let mut document = Document::with_version("1.7");

        let font = document.add_object(dictionary! {
            "Type" => "Font", "Subtype" => "Type1",
            "BaseFont" => "Helvetica", "Encoding" => "WinAnsiEncoding"
        });

        let stream = document.add_object(Stream::new(dictionary! {}, content.to_vec()));

        let page = document.add_object(dictionary! {
            "Type" => "Page", "Contents" => stream,
            "Resources" => dictionary! { "Font" => dictionary! { "F1" => font } }
        });

        Pdf {
            document,
            page_ids: vec![page],
            max_decompressed_size: 1024,
            max_page_fonts: 1,
            max_page_text_size: 3,
        }
    }

    #[test]
    fn form_text_respects_the_text_limit_for_glyphs_arrays_and_new_lines() {
        let mut pdf = document(b"BT /F1 9 Tf (A) Tj 5 0 Td [(B) 3] TJ (C) ' ET");
        assert_eq!(pdf.form_text(FormLayout::JoinedGlyphs).unwrap(), ["ABC"]);
        assert_eq!(pdf.form_text(FormLayout::SeparateFields).unwrap(), ["A", "B", "C"]);
        pdf.max_page_text_size = 2;
        assert_eq!(pdf.form_text(FormLayout::JoinedGlyphs), Err(PdfError));
        assert_eq!(pdf.form_text(FormLayout::SeparateFields), Err(PdfError));
    }

    #[test]
    fn only_horizontal_runs_join_glyphs_and_count_spaces_toward_the_limit() {
        let mut pdf = document(b"BT /F1 9 Tf 1 0 0 -1 42 100 Tm (A) Tj 5 0 Td ( ) Tj 5 0 Td (B) Tj ET");
        let page = pdf.pages(Layout::Horizontal).next().unwrap().unwrap();

        assert_eq!(page.lines().next().unwrap().1[0].1, "A B");
        assert!(matches!(pdf.pages(Layout::Absolute).next(), Some(Err(PdfError))));

        pdf.max_page_text_size = 2;

        assert!(matches!(pdf.pages(Layout::Horizontal).next(), Some(Err(PdfError))));
    }

    #[test]
    fn reads_one_positioned_array_and_charges_every_string_to_the_page_limit() {
        let mut pdf = document(b"BT /F1 9 Tf 42 100 Td [(A) 10 ( ) -5 (B)] TJ ET");
        let page = pdf.pages(Layout::Offset).next().unwrap().unwrap();
        let (y, cells) = page.lines().next().unwrap();

        assert_eq!((cells[0].0, y, cells[0].1.as_str()), (42, 100, "A B"));

        for layout in [Layout::Absolute, Layout::Horizontal] {
            assert!(matches!(pdf.pages(layout).next(), Some(Err(PdfError))));
        }

        pdf.max_page_text_size = 2;

        assert!(matches!(pdf.pages(Layout::Offset).next(), Some(Err(PdfError))));
    }

    #[test]
    fn rejects_ambiguous_or_incomplete_arrays() {
        for run in [
            "[(A)] TJ",
            "[(A)] TJ 2 0 Td [(B)] TJ ET",
            "[(A)] TJ [(B)] TJ ET",
            "[(A) null] TJ ET",
            "[(A)] TJ (B) Tj ET",
        ] {
            let pdf = document(format!("BT /F1 9 Tf 42 100 Td {run}").as_bytes());

            assert!(matches!(pdf.pages(Layout::Offset).next(), Some(Err(PdfError))));
        }
    }

    #[test]
    fn rejects_vertical_moves_rotations_and_unfinished_runs() {
        for content in [
            "BT /F1 9 Tf 1 0 0 -1 42 100 Tm (A) Tj 5 1 Td (B) Tj ET",
            "BT /F1 9 Tf 0 1 -1 0 42 100 Tm (A) Tj ET",
            "BT /F1 9 Tf 1 0 0 -1 42 100 Tm (A) Tj",
        ] {
            let pdf = document(content.as_bytes());

            assert!(matches!(pdf.pages(Layout::Horizontal).next(), Some(Err(PdfError))));
        }
    }

    #[test]
    fn rejects_a_missing_final_page() {
        let mut document = Document::load_mem(&sample_pdf()).unwrap();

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

        assert!(matches!(Pdf::load(&bytes), Err(PdfError)));
    }

    #[test]
    fn rejects_unreadable_content_after_valid_text() {
        let mut document = Document::load_mem(&sample_pdf()).unwrap();
        let first = document.page_iter().next().unwrap();

        document.add_page_contents(first, b"\n(unfinished".to_vec()).unwrap();

        let mut bytes = Vec::new();

        document.save_to(&mut bytes).unwrap();

        let pdf = Pdf::load(&bytes).unwrap();

        assert!(matches!(pdf.pages(Layout::Absolute).next(), Some(Err(PdfError))));
    }

    #[test]
    fn rejects_unreadable_files() {
        assert!(matches!(Pdf::load(b"not a PDF"), Err(PdfError)));
    }

    #[test]
    fn applies_file_and_page_limits_to_the_whole_document() {
        let bytes = sample_pdf();
        let defaults = PdfOptions::default();
        let exact = PdfOptions {
            max_file_size: DataSize::from_bytes(bytes.len()),
            max_pages: 3,
            ..defaults
        };

        assert_eq!(defaults.max_file_size, DataSize::from_mebibytes(16));
        assert_eq!(defaults.max_pages, 1_000);
        assert_eq!(defaults.max_decompressed_size, DataSize::from_bytes(1_048_576));
        assert_eq!(defaults.max_page_fonts, 8);
        assert_eq!(defaults.max_page_text_size, DataSize::from_bytes(32_768));
        assert!(Pdf::load_with_options(&bytes, exact).is_ok());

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
            assert!(matches!(Pdf::load_with_options(&bytes, options), Err(PdfError)));
        }
    }

    #[test]
    fn enforces_each_page_limit_independently_and_accepts_the_exact_size() {
        let bytes = sample_pdf();

        let exact = PdfOptions {
            max_decompressed_size: DataSize::from_bytes(CONTENT.len()),
            max_page_fonts: 2,
            max_page_text_size: DataSize::from_bytes(3),
            ..PdfOptions::default()
        };
        let pdf = Pdf::load_with_options(&bytes, exact).unwrap();

        assert_eq!(
            pdf.pages(Layout::Absolute)
                .collect::<Result<Vec<_>, _>>()
                .unwrap()
                .len(),
            3
        );

        for options in [
            PdfOptions {
                max_decompressed_size: DataSize::from_bytes(CONTENT.len() - 1),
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

            assert!(matches!(pdf.pages(Layout::Absolute).next(), Some(Err(PdfError))));
        }
    }

    #[test]
    fn rejects_unrepresentable_page_sizes() {
        let bytes = sample_pdf();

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
            assert!(matches!(Pdf::load_with_options(&bytes, options), Err(PdfError)));
        }
    }
}
