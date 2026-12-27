//! Whether two documents print the same pages, wherever they come from.
//!
//! [`Compiled::page_fingerprint`] tells whether a page has to be drawn again: it also changes with
//! what is not seen (a label, the place in the source each letter comes from, how what is on the
//! page is put in groups). Here only what is seen counts: letters, lines, pictures and links, each
//! at its place.
//!
//! *Written for Typst 0.14. What to check at an upgrade: `Frame::items`, `FrameItem`, `TextItem`.*

use typst::layout::{Abs, Frame, FrameItem, Point, Transform};
use typst::model::Destination;
use typst::utils::hash128;

use crate::engine::Compiled;

/// The most two places can be apart and be the same, in points: a sum made in another order ends
/// with another last figure.
const APART: f64 = 0.001;

/// One thing seen on a page.
struct Seen {
    /// Its place, size and rotation, as the six numbers of a transformation.
    at: [f64; 6],
    /// What it is, as a number that is the same for the same things.
    what: u128,
    /// Whether it is a letter: two words drawn in another order look the same.
    letter: bool,
}

impl Seen {
    /// Whether two things are the same at the same place.
    fn is(&self, other: &Seen) -> bool {
        self.what == other.what && self.at.iter().zip(&other.at).all(|(one, two)| (one - two).abs() < APART)
    }
}

impl Compiled {
    /// The first page that is not the same in another document, the first being page 0; `None`
    /// when all are. A page more or less is not the same.
    pub(crate) fn first_difference(&self, other: &Compiled) -> Option<usize> {
        let count = self.page_count().max(other.page_count());
        (0..count).find(|page| {
            let (Some(one), Some(two)) = (self.document.pages.get(*page), other.document.pages.get(*page)) else {
                return true;
            };
            let (here, there) = (seen(&one.frame), seen(&two.frame));
            let same_paper = one.frame.size() == two.frame.size() && hash128(&one.fill) == hash128(&two.fill);
            !same_paper || !same(&here, &there)
        })
    }
}

/// Whether the same things are seen, drawn in the same order but for the letters of a line: the words
/// of one read from right to left are drawn in either.
fn same(here: &[Seen], there: &[Seen]) -> bool {
    /// How far apart in the drawing a letter can be: more than a line has.
    const LINE: usize = 400;
    if here.len() != there.len() {
        return false;
    }
    let mut taken = vec![false; there.len()];
    here.iter().enumerate().all(|(rank, one)| {
        let near = rank.saturating_sub(LINE)..(rank + LINE).min(there.len());
        let mut places = std::iter::once(rank).chain(near.filter(|_| one.letter));
        let found = places.find(|at| !taken[*at] && one.is(&there[*at]));
        found.is_some_and(|at| !std::mem::replace(&mut taken[at], true))
    })
}

/// All that is seen in a frame, in the order it is drawn.
fn seen(frame: &Frame) -> Vec<Seen> {
    let mut out = Vec::new();
    look(frame, Transform::identity(), &mut out);
    out
}

/// The numbers of a transformation, the lengths in points.
fn numbers(at: Transform) -> [f64; 6] {
    [at.sx.get(), at.ky.get(), at.kx.get(), at.sy.get(), at.tx.to_pt(), at.ty.to_pt()]
}

/// Adds what is seen in a frame placed so.
fn look(frame: &Frame, placed: Transform, out: &mut Vec<Seen>) {
    for (point, item) in frame.items() {
        let here = placed.pre_concat(Transform::translate(point.x, point.y));
        let mut add = |what: u128| {
            out.push(Seen { at: numbers(here), what, letter: false });
        };
        match item {
            FrameItem::Group(group) => {
                if let Some(clip) = &group.clip {
                    add(hash128(&("clip", clip)));
                }
                look(&group.frame, here.pre_concat(group.transform), out);
                if group.clip.is_some() {
                    // Where what is cut ends: something moved out of it is not the same.
                    out.push(Seen { at: [0.0; 6], what: 0, letter: false });
                }
            }
            FrameItem::Text(text) => {
                // Letter by letter: how Typst cuts a line into pieces is not seen.
                let look = (&text.font, text.size, &text.fill, &text.stroke);
                let mut start = Abs::zero();
                for glyph in &text.glyphs {
                    let moved = Point::new(start + glyph.x_offset.at(text.size), glyph.y_offset.at(text.size));
                    let at = here.pre_concat(Transform::translate(moved.x, moved.y));
                    out.push(Seen { at: numbers(at), what: hash128(&(look, glyph.id)), letter: true });
                    start += glyph.x_advance.at(text.size);
                }
            }
            FrameItem::Shape(shape, _) => add(hash128(shape)),
            FrameItem::Image(image, size, _) => add(hash128(&(image, size))),
            // Where a link inside the document leads is told by what is there, not by a page.
            FrameItem::Link(Destination::Url(address), size) => add(hash128(&(address, size))),
            FrameItem::Link(_, size) => add(hash128(&("inside", size))),
            FrameItem::Tag(_) => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::{Engine, Files};

    /// The first page where two sources differ.
    fn difference(one: &str, two: &str) -> Option<usize> {
        let engine = Engine::new();
        let compile = |source| engine.compile(source, &Files::none()).expect("typeset");
        compile(one).first_difference(&compile(two))
    }

    #[test]
    fn what_is_not_seen_does_not_count() {
        assert_eq!(difference("*Steep* #box[waves]", "#strong[Steep] #box(box[waves])<own>"), None);
        assert_eq!(difference("Steep waves", "Steep #text(font: \"Libertinus Serif\")[waves]"), None);
        // Arabic, whose words are drawn from the last one when they are one piece.
        let words = "\u{645}\u{627} \u{628}\u{627}";
        let marked = format!("#show regex(\"[\u{645}\u{627}\u{628}]+\"): set text(fill: black)\n{words}");
        assert_eq!(difference(words, &marked), None);
    }

    #[test]
    fn a_letter_a_place_a_color_a_link_and_a_page_do() {
        let same = "One\n#pagebreak()\nTwo";
        for other in [
            "One\n#pagebreak()\nToo",
            "One\n#pagebreak()\n#h(1pt)Two",
            "One\n#pagebreak()\n#text(fill: red)[Two]",
            "One\n#pagebreak()\n#link(\"https://example.org\")[Two]",
            "One",
        ] {
            assert_eq!(difference(same, other), Some(1), "{other}");
        }
    }
}
