use std::collections::BTreeMap;

use lopdf::{Document, ObjectId, content::Content};

use crate::{Error, Error::Unsupported, Movement, Source, Statement};

pub(crate) const STREAM_LIMIT: usize = 1024 * 1024;

#[derive(Default)]
pub(crate) struct Page(BTreeMap<i32, Vec<(i32, String)>>);

impl Page {
    pub(crate) fn read(document: &Document, id: ObjectId) -> Result<Self, Error> {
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

    fn lines(&self) -> impl Iterator<Item = (i32, &[(i32, String)])> {
        self.0.iter().rev().map(|(&y, cells)| (y, cells.as_slice()))
    }

    pub(crate) fn pagination(&self, expected: usize) -> Result<usize, Error> {
        let mut footer = self
            .0
            .range(25..=32)
            .next()
            .map(|(_, cells)| cells)
            .ok_or(Unsupported)?
            .iter()
            .rev()
            .map(|(_, text)| text.as_str());
        let total = footer.next().and_then(|v| v.parse().ok()).ok_or(Unsupported)?;

        if (expected > 1
            && self
                .lines()
                .any(|(_, cells)| cells.iter().any(|(x, text)| *x == 353 && text == "IBAN")))
            || total < expected
            || footer.next() != Some("sur")
            || footer.next().and_then(|v| v.parse().ok()) != Some(expected)
            || footer.next() != Some("Page")
            || !self
                .lines()
                .any(|(_, cells)| matches!(cells, [(452, label)] if label == "Relevé EUR"))
        {
            return Err(Unsupported);
        }

        Ok(total)
    }

    fn iban(&self) -> Result<String, Error> {
        let mut labels = self.lines().flat_map(|(_, cells)| {
            cells
                .iter()
                .enumerate()
                .filter(|(_, (x, text))| *x == 353 && text == "IBAN")
                .map(move |(i, _)| (cells, i))
        });
        let (cells, index) = labels.next().ok_or(Unsupported)?;

        if labels.next().is_some() {
            return Err(Unsupported);
        }

        let (_, value) = cells.get(index + 1).filter(|(x, _)| *x == 376).ok_or(Unsupported)?;
        let iban = value.replace(' ', "");
        let bytes = iban.as_bytes();

        if bytes.len() != 27
            || &bytes[..2] != b"FR"
            || !bytes[2..14].iter().all(u8::is_ascii_digit)
            || !bytes[14..25]
                .iter()
                .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
            || !bytes[25..].iter().all(u8::is_ascii_digit)
        {
            return Err(Unsupported);
        }

        let remainder = bytes[4..].iter().chain(&bytes[..4]).fold(0u32, |remainder, &b| {
            if b.is_ascii_digit() {
                (remainder * 10 + u32::from(b - b'0')) % 97
            } else {
                (remainder * 100 + u32::from(b - b'A' + 10)) % 97
            }
        });

        if remainder != 1 {
            return Err(Unsupported);
        }

        Ok(iban)
    }

    pub(crate) fn summary(&self, page: usize) -> Result<Statement, Error> {
        let iban = self.iban()?;

        let mut rows = self.lines().map(|(_, cells)| cells);
        rows.find(|cells| matches!(cells, [(40, label), ..] if label == "Résumé du solde"))
            .ok_or(Unsupported)?;
        let pro = rows
            .find(|cells| matches!(cells, [(43, label), ..] if label == "Pro"))
            .ok_or(Unsupported)?;
        let [
            (43, _),
            (253, opening),
            (335, outgoing),
            (417, incoming),
            (480..=550, closing),
        ] = pro
        else {
            return Err(Unsupported);
        };
        let total = rows.next().ok_or(Unsupported)?;

        if !matches!(total, [(43, label), ..] if label == "Total") || pro[1..] != total[1..] {
            return Err(Error::Totals { page });
        }

        let (start, end) = rows
            .find_map(|cells| match cells {
                [(40, title)] => title.strip_prefix("Transactions Pro de ")?.split_once(" à "),
                _ => None,
            })
            .ok_or(Unsupported)?;

        Ok(Statement {
            iban,
            currency: "EUR",
            start: Statement::date(start).ok_or(Unsupported)?,
            end: Statement::date(end).ok_or(Unsupported)?,
            opening: Statement::money(opening).ok_or(Unsupported)?,
            closing: Statement::money(closing).ok_or(Unsupported)?,
            incoming: Statement::money(incoming).ok_or(Unsupported)?,
            outgoing: Statement::money(outgoing).ok_or(Unsupported)?,
            movements: Vec::new(),
        })
    }

    pub(crate) fn movements(&self, page: usize) -> Result<Vec<Movement>, Error> {
        let mut rows = self.lines();
        let header = [
            (43, "Date"),
            (125, "Description"),
            (335, "Argent sortant"),
            (417, "Argent entrant"),
            (535, "Solde"),
        ];

        rows.find(|(_, cells)| cells.iter().map(|(x, text)| (*x, text.as_str())).eq(header))
            .ok_or(Unsupported)?;
        let mut movements: Vec<Movement> = Vec::new();

        for (y, cells) in rows {
            if y <= 120 {
                if cells.iter().any(|(x, _)| *x == 43) {
                    return Err(Unsupported);
                }
                continue;
            }
            let source = Source {
                page,
                row: movements.len() + 1,
            };

            if let [(125, detail)] | [(125, detail), (335 | 417, _)] = cells {
                let previous = movements.last_mut().ok_or(Error::Rejected(source))?;
                previous.description.push('\n');
                previous.description.push_str(detail);

                if let Some((_, converted)) = cells.get(1) {
                    previous.description.push('\n');
                    previous.description.push_str(converted);
                }
            } else {
                movements.push(Movement::read(source, cells).ok_or(Error::Rejected(source))?);
            }
        }

        Ok(movements)
    }
}
