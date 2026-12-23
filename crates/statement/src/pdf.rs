pub use acebau_pdf::{Cell, Page, PdfOptions};
use acebau_pdf::{Layout, Pdf as Document};

use crate::Error;

/// A bank statement PDF within the selected size and page limits.
pub struct Pdf(Document);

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
        Document::load_with_options(bytes, options)
            .map(Self)
            .map_err(Error::from)
    }

    pub(crate) fn pages(&self) -> impl Iterator<Item = Result<Page, Error>> {
        self.0.pages(Layout::Absolute).map(|page| page.map_err(Error::from))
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
