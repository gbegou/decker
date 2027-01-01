//! What the lengths of a layout may be.
//!
//! The header of a document can be written by hand, so it can say a page 3 points wide, a text of
//! size 0 or margins wider than the paper. Such a value is not used: the one of the template is,
//! and the person is told ([`Refused`]). A window that sends one is refused the change instead.

use crate::length::Length;
use crate::model::{Layout, Page};

/// The least and the most a side of the paper may be, in points: 2.5 cm, and the largest page a
/// PDF may have.
const PAPER: (f64, f64) = (72.0, 14_400.0);
/// The least room the margins and the gaps between columns must leave a column, or the text from
/// top to bottom, in points: about three letters, or three lines.
const ROOM: f64 = 36.0;
/// The most columns a page may have.
const MOST_COLUMNS: u8 = 6;
/// The size of letters, in points.
const LETTERS: (f64, f64) = (1.0, 400.0);
/// The size of captions, as a share of that of the text.
const CAPTIONS: (f64, f64) = (0.5, 1.5);
/// A space above or below something, in points.
const SPACE: (f64, f64) = (0.0, 1_000.0);

/// A value of a layout that cannot be used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refused {
    /// What is wrong, as a sentence: "The page width is 1pt: it must be from 72pt to 14400pt."
    pub fault: String,
    /// What is used instead, as a sentence.
    pub used: String,
}

/// Checks the values of a layout one after the other, and keeps what it refused.
struct Checks {
    /// What was refused.
    refused: Vec<Refused>,
}

impl Checks {
    /// Puts `usual` in place of a number that is not between two others (nor is one that is not a
    /// number). `unit` is printed after each number.
    fn number(&mut self, value: &mut f64, (least, most): (f64, f64), usual: f64, what: &str, unit: &str) {
        if (least..=most).contains(value) {
            return;
        }
        let fault = format!("The {what} is {}{unit}: it must be from {least}{unit} to {most}{unit}.", short(*value));
        self.refused.push(Refused { fault, used: format!("{}{unit} is used.", short(usual)) });
        *value = usual;
    }

    /// The same for a length.
    fn length(&mut self, value: &mut Length, limits: (f64, f64), usual: Length, what: &str) {
        self.number(&mut value.0, limits, usual.0, what, "pt");
    }

    /// The paper, its columns and its margins.
    fn page(&mut self, page: &mut Page, usual: &Page) {
        self.length(&mut page.width, PAPER, usual.width, "page width");
        self.length(&mut page.height, PAPER, usual.height, "page height");
        if !(1..=MOST_COLUMNS).contains(&page.columns) {
            let fault = format!("The page has {} columns: it must have from 1 to {MOST_COLUMNS}.", page.columns);
            self.refused.push(Refused { fault, used: format!("{} is used.", usual.columns) });
            page.columns = usual.columns;
        }
        self.length(&mut page.gutter, SPACE, usual.gutter, "column spacing");
        if Checks::across(page) > page.width.0 {
            let fault = format!("The page has {} columns: its width has no room for them.", page.columns);
            self.refused.push(Refused { fault, used: "1 is used.".into() });
            (page.columns, page.gutter) = (1, usual.gutter);
        }
        self.margins(page, usual);
    }

    /// The least width of the text of a page: that of its columns and the gaps between them.
    fn across(page: &Page) -> f64 {
        ROOM * f64::from(page.columns) + page.gutter.0 * f64::from(page.columns - 1)
    }

    /// The margins, two by two: together they must leave room for text.
    fn margins(&mut self, page: &mut Page, usual: &Page) {
        let across = Checks::across(page);
        let (margins, from) = (&mut page.margins, &usual.margins);
        let sides = [("left and right", across, page.width.0), ("top and bottom", ROOM, page.height.0)];
        let pairs = [
            (&mut margins.left, &mut margins.right, from.left, from.right),
            (&mut margins.top, &mut margins.bottom, from.top, from.bottom),
        ];
        for ((names, needed, side), (one, other, usual_one, usual_other)) in sides.into_iter().zip(pairs) {
            let fits = |one: Length, other: Length| one.0 >= 0.0 && other.0 >= 0.0 && side - one.0 - other.0 >= needed;
            if fits(*one, *other) {
                continue;
            }
            let [was, were] = [one.0, other.0].map(short);
            let fault = format!(
                "The {names} margins are {was}pt and {were}pt: they must leave {needed}pt for the text, out of {}pt.",
                short(side)
            );
            // Those of the template may be too wide for a small page.
            let tenth = Length(((side - needed) / 2.0).clamp(0.0, side / 10.0));
            (*one, *other) = if fits(usual_one, usual_other) { (usual_one, usual_other) } else { (tenth, tenth) };
            self.refused.push(Refused { fault, used: format!("{one} and {other} are used.") });
        }
    }
}

/// A number short enough for a sentence.
fn short(number: f64) -> String {
    if number.abs() < 1e6 {
        format!("{}", (number * 100.0).round() / 100.0)
    } else {
        format!("{number:e}")
    }
}

impl Layout {
    /// Puts the values of `usual` (the template) in place of those that cannot be used, and says
    /// which they were. None for a layout made in decker.
    ///
    /// ```
    /// use decker_layout::{Layout, Length};
    ///
    /// let mut layout = Layout::default();
    /// layout.text.size = Length(0.0);
    /// let refused = layout.keep_within_limits(&Layout::default());
    /// assert_eq!(refused[0].fault, "The text size is 0pt: it must be from 1pt to 400pt.");
    /// assert_eq!(layout, Layout::default());
    /// ```
    pub fn keep_within_limits(&mut self, usual: &Layout) -> Vec<Refused> {
        let mut checks = Checks { refused: Vec::new() };
        checks.page(&mut self.page, &usual.page);
        let (text, own) = (&mut self.text, &usual.text);
        checks.length(&mut text.size, LETTERS, own.size, "text size");
        checks.number(&mut text.leading, (0.0, 10.0), own.leading, "line spacing", "");
        checks.length(&mut text.indent, (-500.0, 500.0), own.indent, "paragraph indent");
        if let Some(spacing) = text.paragraph_spacing.as_mut() {
            checks.number(spacing, (0.0, 20.0), own.paragraph_spacing.unwrap_or(text.leading), "paragraph spacing", "");
        }
        let (headings, own) = (&mut self.headings, &usual.headings);
        for (level, (size, usual)) in headings.sizes.iter_mut().zip(own.sizes).enumerate() {
            checks.length(size, LETTERS, usual, &format!("size of level {} headings", level + 1));
        }
        checks.length(&mut headings.above, SPACE, own.above, "space above headings");
        checks.length(&mut headings.below, SPACE, own.below, "space below headings");
        let (captions, own) = (&mut self.captions, &usual.captions);
        checks.number(&mut captions.size, CAPTIONS, own.size, "size of captions", "");
        for (kind, options) in &mut captions.kinds {
            // 0 is the size the document says.
            if options.size != 0.0 {
                let usual = own.kinds.get(kind).map_or(0.0, |own| own.size);
                checks.number(&mut options.size, CAPTIONS, usual, &format!("size of {kind} captions"), "");
            }
        }
        checks.refused
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bases::bases;

    #[test]
    fn every_template_is_within_the_limits() {
        for base in bases() {
            assert_eq!(base.clone().keep_within_limits(&Layout::default()), [], "{}", base.base);
        }
    }

    #[test]
    fn margins_that_leave_no_room_are_those_of_the_template_or_a_tenth_of_a_small_page() {
        let mut wide = Layout::default();
        wide.page.margins.left = Length(500.0);
        wide.page.margins.top = Length(-3.0);
        assert_eq!(wide.keep_within_limits(&Layout::default()).len(), 2);
        assert_eq!(wide, Layout::default());

        let mut small = Layout::default();
        (small.page.width, small.page.height) = (Length(150.0), Length(150.0));
        let refused = small.keep_within_limits(&Layout::default());
        assert_eq!(refused[0].used, "15pt and 15pt are used.");
        assert_eq!((small.page.width, small.page.margins.right), (Length(150.0), Length(15.0)));
    }

    #[test]
    fn what_is_no_number_or_out_of_measure_is_never_kept() {
        for bad in [0.0, -1.0, f64::NAN, f64::INFINITY, 1e300] {
            let mut layout = Layout::default();
            (layout.page.width, layout.page.height, layout.text.size) = (Length(bad), Length(bad), Length(bad));
            layout.headings.sizes = [Length(bad); 3];
            assert_eq!(layout.keep_within_limits(&Layout::default()).len(), 6, "{bad}");
            assert_eq!(layout, Layout::default());
        }
        let mut columns = Layout::default();
        columns.page.columns = 0;
        columns.page.gutter = Length(f64::NAN);
        assert_eq!(columns.keep_within_limits(&Layout::default()).len(), 2);
        assert_eq!(columns, Layout::default());
    }

    #[test]
    fn columns_the_page_has_no_room_for_are_one_column() {
        let mut narrow = Layout::default();
        (narrow.page.width, narrow.page.columns) = (Length(200.0), 6);
        let refused = narrow.keep_within_limits(&Layout::default());
        assert_eq!(refused[0].fault, "The page has 6 columns: its width has no room for them.");
        assert_eq!(narrow.page.columns, 1);
    }
}
