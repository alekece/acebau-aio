use std::collections::BTreeMap;

use lopdf::{Document, Error as PdfError, LoadOptions, ObjectId, content::Content};

use crate::{Error, Error::Unsupported};

const STREAM_LIMIT: usize = 1024 * 1024;

impl From<PdfError> for Error {
    fn from(_: PdfError) -> Self {
        Unsupported
    }
}

/// A PDF with individually positioned text runs.
pub(crate) struct Pdf(Document);

impl Pdf {
    pub(crate) fn load(bytes: &[u8]) -> Result<Self, Error> {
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

        Ok(Self(document))
    }

    pub(crate) fn pages(&self) -> impl Iterator<Item = Result<Page, Error>> {
        self.0.page_iter().enumerate().map(|(index, id)| {
            if index >= 1000 {
                return Err(Unsupported);
            }

            Page::read(&self.0, id)
        })
    }
}

#[derive(Default)]
pub(crate) struct Page(BTreeMap<i32, Vec<(i32, String)>>);

impl Page {
    fn read(document: &Document, id: ObjectId) -> Result<Self, Error> {
        let fonts = document.get_page_fonts(id)?;

        // Each alias can expand into a separate Unicode map, even for one shared font.
        if fonts.len() > 8 {
            return Err(Unsupported);
        }

        let mut encodings = BTreeMap::new();

        for (name, font) in fonts {
            encodings.insert(name, font.get_font_encoding_with_limit(document, STREAM_LIMIT)?);
        }

        let bytes = document.get_page_content_with_limit(id, STREAM_LIMIT)?;
        let mut page = Self::default();
        let mut font = None;
        let mut position = None;
        let mut remaining = 32 * 1024usize;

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
