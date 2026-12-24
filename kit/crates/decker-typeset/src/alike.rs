//! Whether two documents print the same pages, wherever they come from.
//!
//! [`Compiled::page_fingerprint`] tells whether a page has to be drawn again: it also changes with
//! what is not seen (a label, the place in the source each letter comes from, how what is on the
//! page is put in groups). Here only what is seen counts: letters, lines, pictures and links, each
//! at its place.
//!
//! *Written for Typst 0.14. What to check at an upgrade: `Frame::items`, `FrameItem`, `TextItem`.*

use typst::layout::{Frame, FrameItem, Transform};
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
    pub fn first_difference(&self, other: &Compiled) -> Option<usize> {
        let count = self.page_count().max(other.page_count());
        (0..count).find(|page| {
            let (Some(one), Some(two)) = (self.document.pages.get(*page), other.document.pages.get(*page)) else {
                return true;
            };
            let (here, there) = (seen(&one.frame), seen(&two.frame));
            let same_paper = one.frame.size() == two.frame.size() && hash128(&one.fill) == hash128(&two.fill);
            !same_paper || here.len() != there.len() || !here.iter().zip(&there).all(|(one, two)| one.is(two))
        })
    }
}

/// All that is seen in a frame, in the order it is drawn.
fn seen(frame: &Frame) -> Vec<Seen> {
    let mut out = Vec::new();
    look(frame, Transform::identity(), &mut out);
    out
}

/// Adds what is seen in a frame placed so.
fn look(frame: &Frame, placed: Transform, out: &mut Vec<Seen>) {
    for (point, item) in frame.items() {
        let here = placed.pre_concat(Transform::translate(point.x, point.y));
        let mut add = |what: u128| {
            let at = [here.sx.get(), here.ky.get(), here.kx.get(), here.sy.get(), here.tx.to_pt(), here.ty.to_pt()];
            out.push(Seen { at, what });
        };
        match item {
            FrameItem::Group(group) => {
                if let Some(clip) = &group.clip {
                    add(hash128(&("clip", clip)));
                }
                look(&group.frame, here.pre_concat(group.transform), out);
                if group.clip.is_some() {
                    // Where what is cut ends: something moved out of it is not the same.
                    out.push(Seen { at: [0.0; 6], what: 0 });
                }
            }
            FrameItem::Text(text) => {
                let glyphs =
                    text.glyphs.iter().map(|glyph| (glyph.id, glyph.x_advance, glyph.x_offset, glyph.y_offset));
                let look = (&text.font, text.size, &text.fill, &text.stroke);
                add(hash128(&(look, glyphs.collect::<Vec<_>>())));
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
