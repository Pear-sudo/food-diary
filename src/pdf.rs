//! Just enough PDF for the diary export: headings, wrapped text and tables that flow
//! across A4 pages, in the Helvetica every PDF reader already has.

use pdf_writer::{Content, Finish, Name, Pdf, Rect, Ref, Str};

const WIDTH: f32 = 595.0;
const HEIGHT: f32 = 842.0;
const MARGIN: f32 = 36.0;
const BODY: f32 = 9.0;
const PADDING: f32 = 5.0;

/// Advance widths of Helvetica, in thousandths of the font size, for ' ' to '~'.
#[rustfmt::skip]
const HELVETICA: [u16; 95] = [
    278, 278, 355, 556, 556, 889, 667, 191, 333, 333, 389, 584, 278, 333, 278, 278,
    556, 556, 556, 556, 556, 556, 556, 556, 556, 556, 278, 278, 584, 584, 584, 556,
    1015, 667, 667, 722, 722, 667, 611, 778, 722, 278, 500, 667, 556, 833, 722, 778,
    667, 778, 722, 667, 611, 722, 667, 944, 667, 667, 611, 278, 278, 278, 469, 556,
    333, 556, 556, 500, 556, 556, 278, 556, 556, 222, 222, 500, 222, 833, 556, 556,
    556, 556, 333, 500, 278, 556, 500, 722, 500, 500, 500, 334, 260, 334, 584,
];

/// Windows-1252 characters 0x80 to 0x9F, where it differs from Latin-1.
const CP1252: &str = "€\u{81}‚ƒ„…†‡ˆ‰Š‹Œ\u{8d}Ž\u{8f}\u{90}‘’“”•–—˜™š›œ\u{9d}žŸ";

#[derive(Clone, Copy, PartialEq)]
enum Font {
    Regular,
    Bold,
    Italic,
}

impl Font {
    const ALL: [(Self, Name<'static>, Name<'static>); 3] = [
        (Self::Regular, Name(b"F1"), Name(b"Helvetica")),
        (Self::Bold, Name(b"F2"), Name(b"Helvetica-Bold")),
        (Self::Italic, Name(b"F3"), Name(b"Helvetica-Oblique")),
    ];

    fn resource(self) -> Name<'static> {
        Self::ALL.iter().find(|(font, ..)| *font == self).map_or(Name(b"F1"), |(_, name, _)| *name)
    }
}

/// Width of one encoded byte. Outside ASCII this errs on the wide side, which can only
/// make a line wrap slightly early.
fn advance(byte: u8, size: f32) -> f32 {
    let width = match byte {
        b' '..=b'~' => HELVETICA[usize::from(byte - b' ')],
        0x80..=0x9f | 0xc0..=0xdf => 1000,
        _ => 611,
    };
    f32::from(width) * size / 1000.0
}

pub struct Document {
    pages: Vec<Content>,
    /// Baseline-free cursor: the top of the next thing drawn on the current page.
    y: f32,
    /// Set when text held a character Helvetica cannot show.
    lossy: bool,
}

impl Document {
    pub fn new() -> Self {
        Self { pages: vec![Content::new()], y: HEIGHT - MARGIN, lossy: false }
    }

    pub fn title(&mut self, text: &str) {
        self.paragraph(text, Font::Bold, 16.0);
    }

    pub fn heading(&mut self, text: &str) {
        // Leave room for a couple of lines, so a heading is not stranded at the bottom.
        if self.y < MARGIN + 70.0 {
            self.new_page();
        }
        self.y -= 10.0;
        self.paragraph(text, Font::Bold, 11.0);
        self.y -= 2.0;
    }

    pub fn text(&mut self, text: &str) {
        self.paragraph(text, Font::Regular, BODY);
    }

    pub fn small(&mut self, text: &str) {
        self.y -= 3.0;
        self.paragraph(text, Font::Italic, 8.0);
    }

    pub fn table<const N: usize>(
        &mut self,
        headers: [&str; N],
        weights: [f32; N],
        rows: impl Iterator<Item = [String; N]>,
    ) {
        let unit = (WIDTH - 2.0 * MARGIN) / weights.iter().sum::<f32>();
        let widths = weights.map(|weight| weight * unit);
        let header = headers.map(|text| vec![self.encode(text)]);
        let line = line_height(BODY);
        self.row(&header, &widths, true);

        for row in rows {
            let mut cells = row.map(|text| self.encode(&text));
            let mut lines: [Vec<Vec<u8>>; N] = std::array::from_fn(|i| {
                wrap(&std::mem::take(&mut cells[i]), widths[i] - 2.0 * PADDING, BODY)
            });
            loop {
                let needed = lines.iter().map(Vec::len).max().unwrap_or(0);
                let fits = ((self.y - MARGIN - 2.0 * PADDING) / line).max(0.0) as usize;
                if needed <= fits {
                    self.row(&lines, &widths, false);
                    break;
                }
                // A row moves to the next page whole, unless it is longer than a page.
                let page = ((HEIGHT - 2.0 * MARGIN - 4.0 * PADDING) / line) as usize - 1;
                if needed > page && fits > 0 {
                    let head = lines.each_mut().map(|cell| {
                        let rest = cell.split_off(fits.min(cell.len()));
                        std::mem::replace(cell, rest)
                    });
                    self.row(&head, &widths, false);
                }
                self.new_page();
                self.row(&header, &widths, true);
            }
        }
    }

    pub fn finish(mut self) -> Vec<u8> {
        if self.lossy {
            self.y -= 6.0;
            self.small(
                "Some characters could not be shown in this PDF and appear as \"?\". The CSV \
                 export contains the complete text.",
            );
        }
        let mut pdf = Pdf::new();
        let (catalog, tree) = (Ref::new(1), Ref::new(2));
        let font = |index: usize| Ref::new(3 + index as i32);
        let page = |index: usize| Ref::new(10 + 2 * index as i32);
        let content = |index: usize| Ref::new(11 + 2 * index as i32);

        pdf.catalog(catalog).pages(tree);
        pdf.pages(tree).kids((0..self.pages.len()).map(page)).count(self.pages.len() as i32);
        for (index, (_, _, base)) in Font::ALL.iter().enumerate() {
            pdf.type1_font(font(index))
                .base_font(*base)
                .encoding_predefined(Name(b"WinAnsiEncoding"));
        }
        for (index, drawn) in self.pages.into_iter().enumerate() {
            let mut entry = pdf.page(page(index));
            entry.parent(tree).media_box(Rect::new(0.0, 0.0, WIDTH, HEIGHT));
            entry.contents(content(index));
            let mut resources = entry.resources();
            let mut fonts = resources.fonts();
            for (slot, (_, name, _)) in Font::ALL.iter().enumerate() {
                fonts.pair(*name, font(slot));
            }
            fonts.finish();
            resources.finish();
            entry.finish();
            pdf.stream(content(index), &drawn.finish());
        }
        pdf.finish()
    }

    fn page(&mut self) -> &mut Content {
        self.pages.last_mut().expect("a document always has a page")
    }

    fn new_page(&mut self) {
        self.pages.push(Content::new());
        self.y = HEIGHT - MARGIN;
    }

    fn paragraph(&mut self, text: &str, font: Font, size: f32) {
        let encoded = self.encode(text);
        for line in wrap(&encoded, WIDTH - 2.0 * MARGIN, size) {
            if self.y - line_height(size) < MARGIN {
                self.new_page();
            }
            self.show(MARGIN, self.y - size, &line, font, size);
            self.y -= line_height(size);
        }
    }

    /// Draws one row whose cells are already wrapped and known to fit.
    fn row<const N: usize>(&mut self, cells: &[Vec<Vec<u8>>; N], widths: &[f32; N], header: bool) {
        let lines = cells.iter().map(Vec::len).max().unwrap_or(0).max(1);
        let height = lines as f32 * line_height(BODY) + 2.0 * PADDING;
        let bottom = self.y - height;
        let mut x = MARGIN;
        for (cell, width) in cells.iter().zip(widths) {
            let page = self.page();
            if header {
                page.set_fill_rgb(55.0 / 255.0, 65.0 / 255.0, 81.0 / 255.0);
                page.rect(x, bottom, *width, height).fill_nonzero();
            }
            page.set_stroke_gray(0.6).rect(x, bottom, *width, height).stroke();
            page.set_fill_gray(if header { 1.0 } else { 0.0 });
            let font = if header { Font::Bold } else { Font::Regular };
            for (index, line) in cell.iter().enumerate() {
                let y = self.y - PADDING - BODY - index as f32 * line_height(BODY);
                self.show(x + PADDING, y, line, font, BODY);
            }
            self.page().set_fill_gray(0.0);
            x += width;
        }
        self.y = bottom;
    }

    fn show(&mut self, x: f32, y: f32, line: &[u8], font: Font, size: f32) {
        self.page()
            .begin_text()
            .set_font(font.resource(), size)
            .next_line(x, y)
            .show(Str(line))
            .end_text();
    }

    /// Encodes for the built-in fonts, which only cover Western European characters.
    /// Anything else becomes "?" and is owned up to at the end of the document.
    fn encode(&mut self, text: &str) -> Vec<u8> {
        text.chars()
            .map(|c| match c {
                '\t' | '\r' => b' ',
                '\n' | ' '..='~' => c as u8,
                '\u{a0}'..='\u{ff}' => c as u32 as u8,
                _ => match CP1252.chars().position(|known| known == c) {
                    Some(index) => 0x80 + index as u8,
                    None => {
                        self.lossy = true;
                        b'?'
                    }
                },
            })
            .collect()
    }
}

fn line_height(size: f32) -> f32 {
    size * 1.3
}

/// Breaks encoded text into lines at spaces, splitting words too long for a line.
fn wrap(text: &[u8], width: f32, size: f32) -> Vec<Vec<u8>> {
    let mut lines = Vec::new();
    for paragraph in text.split(|&b| b == b'\n') {
        let mut line: Vec<u8> = Vec::new();
        let mut used = 0.0;
        for &byte in paragraph {
            let step = advance(byte, size);
            if used + step > width && !line.is_empty() {
                let rest = match line.iter().rposition(|&b| b == b' ') {
                    // The space that ends a line is dropped along with any after it.
                    _ if byte == b' ' => Vec::new(),
                    Some(space) => {
                        let rest = line.split_off(space + 1);
                        line.pop();
                        rest
                    }
                    None => Vec::new(),
                };
                lines.push(std::mem::replace(&mut line, rest));
                used = line.iter().map(|&b| advance(b, size)).sum();
                if byte == b' ' {
                    continue;
                }
            }
            line.push(byte);
            used += step;
        }
        lines.push(line);
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wrapping_loses_no_words_and_respects_the_width() {
        let text = "one two three fourfourfourfourfourfour five six\nseven";
        let lines = wrap(text.as_bytes(), 60.0, 9.0);
        for line in &lines {
            assert!(line.iter().map(|&b| advance(b, 9.0)).sum::<f32>() <= 60.0);
        }
        let squash = |s: &[u8]| -> Vec<u8> {
            s.iter().copied().filter(|b| !b.is_ascii_whitespace()).collect()
        };
        let kept: Vec<u8> = lines.iter().flat_map(|l| squash(l)).collect();
        assert_eq!(kept, squash(text.as_bytes()));
    }

    #[test]
    fn a_row_longer_than_a_page_is_split_instead_of_cut_off() {
        let mut doc = Document::new();
        doc.table(["A"], [1.0], std::iter::once(["line\n".repeat(200)]));
        assert!(doc.pages.len() >= 3);
    }

    #[test]
    fn unsupported_characters_are_reported() {
        let mut doc = Document::new();
        assert_eq!(doc.encode("Crème — 5 €"), b"Cr\xe8me \x97 5 \x80");
        assert!(!doc.lossy);
        doc.encode("豆腐");
        assert!(doc.lossy);
    }
}
