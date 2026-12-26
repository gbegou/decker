//! The text of a PDF, and what the file says of itself.
//!
//! A PDF draws letters at places; it has no words, lines or paragraphs. They are found again
//! from the places: a letter below the last one starts a line, a gap wider than the letters
//! are apart is a space, a taller step between lines is a new paragraph. The order is the one
//! the file draws in, which for a paper set by LaTeX or a publisher is the reading order,
//! column after column. Formulas come out as their letters in a row. A scanned paper has no
//! letters, and gives an empty text: decker does not read pictures of words.
//!
//! It is all done here, on this computer.

use std::ops::Range;
use std::sync::Arc;

use hayro_interpret::font::Glyph;
use hayro_interpret::hayro_cmap::BfString;
use hayro_interpret::hayro_syntax::Pdf;
use hayro_interpret::{
    interpret_page, BlendMode, ClipPath, Context, Device, GlyphDrawMode, Image, InterpreterCache, InterpreterSettings,
    Paint, PathDrawMode, SoftMask, TransformExt,
};
use kurbo::{Affine, BezPath, Point, Rect};

/// A PDF, to read its text.
pub struct Paper {
    /// The file, as `hayro` reads it.
    pdf: Pdf,
}

/// Why a PDF cannot be read.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("This file is not a readable PDF.")]
pub struct NotAPdf;

/// What a PDF says of itself, when it does. Many say nothing, or the name of the file they were
/// made from.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct About {
    /// The title it gives itself; empty for none.
    pub title: String,
    /// The authors, as written: often `A. One and B. Two`, or separated by commas.
    pub author: String,
}

impl Paper {
    /// Reads a PDF from its bytes.
    ///
    /// # Errors
    ///
    /// When they are not one, or it has no page.
    pub fn read(bytes: Vec<u8>) -> Result<Paper, NotAPdf> {
        let pdf = Pdf::new(Arc::new(bytes)).map_err(|_| NotAPdf)?;
        if pdf.pages().is_empty() {
            return Err(NotAPdf);
        }
        Ok(Paper { pdf })
    }

    /// How many pages it has.
    #[must_use]
    pub fn pages(&self) -> usize {
        self.pdf.pages().len()
    }

    /// What it says of itself.
    #[must_use]
    pub fn about(&self) -> About {
        let said = |bytes: Option<&[u8]>| bytes.map(words_of).unwrap_or_default();
        let metadata = self.pdf.metadata();
        About { title: said(metadata.title.as_deref()), author: said(metadata.author.as_deref()) }
    }

    /// The text of some pages (from 0), one text for each that exists.
    #[must_use]
    pub fn text(&self, pages: Range<usize>) -> Vec<String> {
        let all = self.pdf.pages();
        let settings = InterpreterSettings::default();
        let read = |rank: usize| {
            let page = all.get(rank)?;
            let cache = InterpreterCache::new();
            let (width, height) = page.render_dimensions();
            let whole = Rect::new(0.0, 0.0, f64::from(width), f64::from(height));
            let mut context =
                Context::new(page.initial_transform(true).to_kurbo(), whole, &cache, page.xref(), settings.clone());
            let mut letters = Letters::default();
            interpret_page(page, &mut context, &mut letters);
            Some(letters.done())
        };
        pages.map_while(read).collect()
    }
}

/// A text of the file's own description: UTF-16 with a mark, else Latin letters.
fn words_of(bytes: &[u8]) -> String {
    let text: String = match bytes {
        [0xFE, 0xFF, rest @ ..] => {
            let units = rest.as_chunks::<2>().0.iter().map(|pair| u16::from_be_bytes(*pair));
            char::decode_utf16(units).map(|letter| letter.unwrap_or(char::REPLACEMENT_CHARACTER)).collect()
        }
        [0xEF, 0xBB, 0xBF, rest @ ..] => String::from_utf8_lossy(rest).into_owned(),
        _ => match std::str::from_utf8(bytes) {
            Ok(text) => text.to_string(),
            Err(_) => bytes.iter().map(|byte| char::from(*byte)).collect(),
        },
    };
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A drawing surface that notes the letters instead of drawing them.
#[derive(Default)]
struct Letters {
    /// The text so far.
    text: String,
    /// Where the last letter ended, and how tall it was; `None` before the first.
    last: Option<Placed>,
    /// The height of the last step from a line to the next, to tell a paragraph.
    step: f64,
}

/// Letters joined in one sign, written apart: a word is then found by who searches it.
fn spelled(letter: &str) -> String {
    const JOINED: [(&str, &str); 5] = [("ﬃ", "ffi"), ("ﬄ", "ffl"), ("ﬀ", "ff"), ("ﬁ", "fi"), ("ﬂ", "fl")];
    JOINED.iter().fold(letter.to_string(), |text, (sign, letters)| text.replace(sign, letters))
}

/// Where a letter stands.
#[derive(Clone, Copy)]
struct Placed {
    /// The left end of its foot.
    start: Point,
    /// The right end of its foot.
    end: Point,
    /// The size of its font on the page.
    size: f64,
}

impl Letters {
    /// The text, without spaces at the ends of the lines.
    fn done(self) -> String {
        let lines: Vec<&str> = self.text.lines().map(str::trim_end).collect();
        lines.join("\n").trim().to_string()
    }

    /// Adds a letter (or the few letters one sign stands for: `ﬁ`).
    fn add(&mut self, letter: &str, at: Placed) {
        if let Some(last) = self.last {
            self.separate(last, at);
        }
        self.last = Some(at);
        if letter.trim().is_empty() {
            // Several spaces in a row are one.
            if !self.text.ends_with([' ', '\n']) {
                self.text.push(' ');
            }
        } else {
            self.text.push_str(&spelled(letter));
        }
    }

    /// Writes what stands between two letters: nothing, a space, a line, an empty line.
    fn separate(&mut self, last: Placed, at: Placed) {
        let size = last.size.max(at.size).max(0.1);
        let down = (at.start.y - last.start.y).abs();
        let gap = at.start.x - last.end.x;
        // An exponent stands higher and follows; a new line goes back or far down.
        if down > size * 0.8 || (down > size * 0.3 && gap < -size) {
            while self.text.ends_with(' ') {
                self.text.pop();
            }
            // A word cut at the end of the line is one word again.
            if self.text.ends_with('-')
                && down < size * 2.0
                && self.text.chars().rev().nth(1).is_some_and(char::is_lowercase)
            {
                self.text.pop();
                return;
            }
            let paragraph = down > self.step.max(size * 1.15) * 1.3;
            self.text.push_str(if paragraph { "\n\n" } else { "\n" });
            if !paragraph {
                self.step = down;
            }
        } else if gap > size * 0.17 && !self.text.ends_with([' ', '\n']) {
            self.text.push(' ');
        }
    }
}

impl<'a> Device<'a> for Letters {
    fn draw_glyph(
        &mut self,
        glyph: &Glyph<'a>,
        transform: Affine,
        glyph_transform: Affine,
        _: &Paint<'a>,
        _: &GlyphDrawMode,
    ) {
        let Some(letter) = glyph.as_unicode() else { return };
        let letter = match letter {
            BfString::Char(one) => one.to_string(),
            BfString::String(several) => several,
        };
        // The width in thousandths of the size: a letter without one is as wide as most.
        let width = match glyph {
            Glyph::Outline(outline) => f64::from(outline.advance_width().unwrap_or(500.0)),
            Glyph::Type3(_) => 500.0,
        };
        let place = transform * glyph_transform;
        let (start, end) = (place * Point::ZERO, place * Point::new(width, 0.0));
        let size = (place * Point::new(0.0, 1000.0) - start).hypot();
        self.add(&letter, Placed { start, end, size });
    }

    fn set_soft_mask(&mut self, _: Option<SoftMask<'a>>) {}
    fn set_blend_mode(&mut self, _: BlendMode) {}
    fn draw_path(&mut self, _: &BezPath, _: Affine, _: &Paint<'a>, _: &PathDrawMode) {}
    fn push_clip_path(&mut self, _: &ClipPath) {}
    fn push_transparency_group(&mut self, _: f32, _: Option<SoftMask<'a>>, _: BlendMode) {}
    fn draw_image(&mut self, _: Image<'a, '_>, _: Affine) {}
    fn pop_clip_path(&mut self) {}
    fn pop_transparency_group(&mut self) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A letter of size 10 at a place.
    fn at(x: f64, y: f64) -> Placed {
        Placed { start: Point::new(x, y), end: Point::new(x + 5.0, y), size: 10.0 }
    }

    /// What is read when these texts are drawn, letter after letter, each from its place.
    fn read(drawn: &[(&str, f64, f64)]) -> String {
        let mut letters = Letters::default();
        for (text, x, y) in drawn {
            for (rank, letter) in text.chars().enumerate() {
                letters.add(&letter.to_string(), at(x + 5.0 * rank as f64, *y));
            }
        }
        letters.done()
    }

    #[test]
    fn words_lines_and_paragraphs_come_from_the_places_of_the_letters() {
        assert_eq!(read(&[("two", 0.0, 0.0), ("words", 18.0, 0.0)]), "two words");
        assert_eq!(read(&[("one", 0.0, 0.0), ("two", 0.0, 12.0), ("three", 0.0, 34.0)]), "one\ntwo\n\nthree");
        assert_eq!(read(&[("strati-", 0.0, 0.0), ("fied", 0.0, 12.0)]), "stratified");
        assert_eq!(read(&[("U", 0.0, 0.0), ("2", 5.0, -4.0)]), "U2", "an exponent stays on its line");
        assert_eq!(read(&[("ﬁn", 0.0, 0.0)]), "fin");
    }

    #[test]
    fn the_description_is_read_in_the_ways_it_is_written() {
        assert_eq!(words_of(b"Tides  at\nsea"), "Tides at sea");
        assert_eq!(words_of(&[0xFE, 0xFF, 0x00, 0xC9, 0x00, 0x74]), "Ét");
        assert_eq!(words_of(&[0xC9, b't']), "Ét");
    }

    #[test]
    fn what_is_not_a_pdf_is_refused() {
        assert!(Paper::read(b"hello".to_vec()).is_err());
        assert!(Paper::read(Vec::new()).is_err());
    }
}
