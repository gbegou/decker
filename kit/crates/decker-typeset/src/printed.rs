//! The words printed on a page, read back from the page itself.
//!
//! What a reader of the paper sees, numbers included: "Figure 3" is there only when Typst
//! printed it. The tests check numbers and citations with it, which the source that is
//! compiled cannot show (it holds a reference, not the number it prints).
//!
//! *Written for Typst 0.14. What to check at an upgrade: `Frame::items`, `FrameItem`.*

use typst::layout::{Frame, FrameItem, Point};

use crate::engine::Compiled;

/// The part of the size of the letters two pieces of text may be apart and still be of one
/// word: a gap that is wider is a space.
const GAP: f64 = 0.12;

/// The words of a page while they are gathered.
#[derive(Default)]
struct Printed {
    /// The words so far.
    text: String,
    /// Where the last piece ended: its right side and its baseline, in points.
    end: Option<(f64, f64)>,
}

impl Compiled {
    /// The words printed on a page, in the order they were set, a line for each line of the
    /// page; `None` when there is no such page. The first page is page 0.
    pub fn page_text(&self, page: usize) -> Option<String> {
        let page = self.document.pages.get(page)?;
        let mut printed = Printed::default();
        printed.frame(&page.frame, Point::zero());
        Some(printed.text)
    }
}

impl Printed {
    /// Adds what a frame prints. Groups that are turned or scaled are read as if they were
    /// not: only the order and the spaces depend on places.
    fn frame(&mut self, frame: &Frame, from: Point) {
        for (position, item) in frame.items() {
            let here = from + *position;
            match item {
                FrameItem::Group(group) => {
                    self.frame(&group.frame, here + Point::new(group.transform.tx, group.transform.ty));
                }
                FrameItem::Text(text) => {
                    let (left, baseline) = (here.x.to_pt(), here.y.to_pt());
                    let size = text.size.to_pt();
                    if let Some((right, before)) = self.end {
                        // Raised and lowered letters stay on their line.
                        if (baseline - before).abs() > 0.8 * size {
                            self.text.push('\n');
                        } else if left - right > GAP * size && !self.text.ends_with(' ') {
                            self.text.push(' ');
                        }
                    }
                    self.text.push_str(&text.text.replace("\u{a0}", " "));
                    self.end = Some((left + text.width().to_pt(), baseline));
                }
                _ => {}
            }
        }
    }
}
