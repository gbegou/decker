//! The captions and the credits of the pictures of the slides, as PowerPoint has them: texts.
//!
//! PowerPoint has no caption of a picture. Before the slides are written, a picture with words under it becomes
//! a group: the picture, then a text for each. The group has the place, the rotation and the builds of the
//! element, so that all of it comes together. The credits printed in the corner or at the foot of a slide are a
//! text over the rest, and the list of the credits a text too; that of the notations is a table. None of it
//! follows the pictures or the formulas any more.

use std::borrow::Cow;

use decker_doc::{Align, CreditPlace, Credited, Picture};
use decker_science::notations::NotationSet;
use decker_slides::{
    picture_credits, Container, Credits, Element, ElementAttrs, ElementKind, Group, Operation, Output, Paragraph,
    PictureBox, Presentation, Rect, SlideId, TextBody, TextBox, VerticalAlign,
};
use decker_text::{Paint, Text};
use decker_typeset::slides::{corner_height, credits_away};

/// The size of the texts of a slide whose layout says none, as on decker's pages.
const USUAL_SIZE: f64 = 20.0;

/// The sizes of a caption and of a credit, as shares of that of the text, as on decker's pages.
const CAPTION: f64 = 0.7;
/// See [`CAPTION`].
const CREDIT: f64 = 0.5;

/// The height of a line of text, in its size, and the space PowerPoint keeps over and under a text, in points.
const LINE: f64 = 1.2;
/// See [`LINE`].
const AROUND: f64 = 7.2;

/// The size of the list when it says none.
const LIST_SIZE: f64 = 18.0;

/// The presentation with the captions and the credits its slides show as texts; itself when there are none.
pub(super) fn spelled_out<'p>(presentation: &'p Presentation, set: Option<&NotationSet>) -> Cow<'p, Presentation> {
    let mut spelled = Cow::Borrowed(presentation);
    for slide in presentation.slides() {
        let look = presentation.look_of(slide);
        let size = look.layout.style.size.unwrap_or(USUAL_SIZE);
        let container = Container::Slide(slide.id);
        for (index, element) in slide.elements.iter().enumerate() {
            let mut kind = element.kind.clone();
            // The ids of what is made come from the copy, which is made when there is something to make.
            let mut made = Maker { spelled: &mut spelled, set, size };
            if !made.change(&mut kind, element.attrs.rect) {
                continue;
            }
            let element = Element { kind, ..element.clone() };
            let changes = [
                Operation::RemoveElement { element: element.id },
                Operation::InsertElement { container: container.clone(), index, element },
            ];
            // The element was just found there: neither can fail.
            changes.into_iter().for_each(|change| drop(spelled.to_mut().apply(change)));
        }
        away(presentation, slide.id, &mut spelled);
    }
    spelled
}

/// What makes the texts of a slide.
struct Maker<'m, 'p, 's> {
    /// The copy they go in, for their ids.
    spelled: &'m mut Cow<'p, Presentation>,
    /// The notations of the presentation.
    set: Option<&'s NotationSet>,
    /// The size of the texts of the slide.
    size: f64,
}

impl Maker<'_, '_, '_> {
    /// Changes an element, or those inside it, that show a caption or a credit; whether something changed. `rect` is
    /// its rectangle in points.
    fn change(&mut self, kind: &mut ElementKind, rect: Rect) -> bool {
        match kind {
            ElementKind::Picture(picture) => match self.under(picture, rect) {
                Some(group) => {
                    *kind = group;
                    true
                }
                None => false,
            },
            ElementKind::Credits(credits) => {
                *kind = list(&picture_credits(self.spelled, Some(Output::Talk)), credits);
                true
            }
            ElementKind::Symbols(symbols) => {
                let nothing = || ElementKind::Text(TextBox::default());
                *kind = super::notations::table(self.spelled, self.set, symbols, rect).unwrap_or_else(nothing);
                true
            }
            ElementKind::Group(group) => {
                let mut changed = false;
                for child in &mut group.elements {
                    let place = child.attrs.rect.outside(&rect);
                    changed |= self.change(&mut child.kind, place);
                }
                changed
            }
            _ => false,
        }
    }

    /// The group of a picture and of the words under it; `None` when it has none.
    fn under(&mut self, picture: &PictureBox, rect: Rect) -> Option<ElementKind> {
        let known = self.spelled.meta.credit(&picture.picture.source);
        let credit = known.filter(|_| picture.picture.credit == CreditPlace::Under).map(decker_doc::Credit::text);
        let caption = Some(picture.picture.caption.clone()).filter(|caption| !caption.is_empty());
        let mut texts = Vec::new();
        texts.extend(credit.map(|text| line(text, self.size * CREDIT, Align::Right)));
        texts.extend(caption.map(|text| line(text, self.size * CAPTION, Align::Center)));
        if texts.is_empty() || rect.height <= 0.0 {
            return None;
        }
        // Shares of the height of the element, from its foot.
        let heights: Vec<f64> = texts.iter().map(|text| height_of(text, rect.width) / rect.height).collect();
        let mut top = (1.0 - heights.iter().sum::<f64>()).max(0.1);
        let bare = Picture { caption: Text::new(), ..picture.picture.clone() };
        let bare = ElementKind::Picture(PictureBox { picture: bare, ..picture.clone() });
        // Smaller, not flatter: the group has the proportions of the picture, which then has its own.
        let mut elements = vec![self.element(Rect::new((1.0 - top) / 2.0, 0.0, top, top), bare)];
        for (text, height) in texts.into_iter().zip(heights) {
            elements.push(self.element(Rect::new(0.0, top, 1.0, height), text));
            top += height;
        }
        Some(ElementKind::Group(Group { elements }))
    }

    /// An element of a new id.
    fn element(&mut self, rect: Rect, kind: ElementKind) -> Element {
        self.spelled.to_mut().new_element(ElementAttrs { rect, ..ElementAttrs::default() }, kind)
    }
}

/// A box of one text, of a size.
fn line(text: Text, size: f64, align: Align) -> ElementKind {
    let paragraph = Paragraph { text, align: Some(align), size: Some(size), ..Paragraph::default() };
    ElementKind::Text(TextBox {
        body: TextBody { paragraphs: vec![paragraph], ..TextBody::default() },
        ..TextBox::default()
    })
}

/// About how high such a box is, for words that go on several lines: half its size is the width of a
/// letter, on the whole.
fn height_of(kind: &ElementKind, width: f64) -> f64 {
    let ElementKind::Text(TextBox { body, .. }) = kind else { return 0.0 };
    let paragraph = |paragraph: &Paragraph| {
        let size = paragraph.size.unwrap_or(USUAL_SIZE);
        let long = paragraph.text.to_plain().chars().count() as f64 * size * 0.5;
        (long / (width - 2.0 * AROUND).max(size)).ceil().max(1.0) * size * LINE
    };
    AROUND + body.paragraphs.iter().map(paragraph).sum::<f64>()
}

/// The list of the credits as a text, smaller when it does not fit.
fn list(entries: &[Credited], credits: &Credits) -> ElementKind {
    let size = Some(credits.size.unwrap_or(LIST_SIZE));
    let paragraphs = entries.iter().map(|entry| Paragraph { text: entry.text(), size, ..Paragraph::default() });
    let body = TextBody { paragraphs: paragraphs.collect(), shrink: true, ..TextBody::default() };
    ElementKind::Text(TextBox { body, ..TextBox::default() })
}

/// Adds the credits a slide prints in its corner and at its foot, over the rest, on a veil of its background.
fn away(presentation: &Presentation, id: SlideId, spelled: &mut Cow<'_, Presentation>) {
    let Some(slide) = presentation.slide(id) else { return };
    let look = presentation.look_of(slide);
    let page = presentation.settings.size;
    let size = page.height / 54.0;
    let lines = credits_away(presentation, &look.layout, slide).into_iter().zip([Align::Right, Align::Center]);
    for (credits, align) in lines {
        let mut text = Text::new();
        for credit in &credits {
            text.append(Text::plain(if text.is_empty() { "" } else { " · " }));
            text.append(credit.text());
        }
        if text.is_empty() {
            continue;
        }
        // As wide as the words are, about, so that the veil hides no more than it must.
        let width = (text.to_plain().chars().count() as f64 * size * 0.55 + 2.0 * AROUND).min(page.width);
        let height = AROUND + size * LINE;
        let x = if align == Align::Right { page.width - width } else { (page.width - width) / 2.0 };
        let mut kind = line(text, size, align);
        if let ElementKind::Text(text_box) = &mut kind {
            text_box.fill = Some(Paint::Fixed(look.behind).seen_at(75));
            text_box.body.align = Some(VerticalAlign::Bottom);
        }
        let over = if align == Align::Right { corner_height(presentation, &look.layout, slide) } else { 0.0 };
        let rect = Rect::new(x, page.height - height - over, width, height);
        let copy = spelled.to_mut();
        copy.push_element(&Container::Slide(id), ElementAttrs { rect, ..ElementAttrs::default() }, kind);
    }
}

#[cfg(test)]
mod tests {
    use decker_doc::{Credit, PictureInfo};
    use decker_slides::SlideAttrs;

    use super::*;

    #[test]
    fn the_words_under_a_turned_picture_turn_with_it_and_are_not_on_it() {
        let mut presentation = Presentation::new();
        let credit = Credit { author: "Ana".into(), ..Credit::default() };
        presentation.meta.set_picture(PictureInfo { file: "tank.png".into(), credit, ..PictureInfo::default() });
        let slide = Container::Slide(presentation.push_slide(SlideAttrs::default()));
        let caption = Text::plain("The tank");
        let picture = Picture { source: "tank.png".into(), credit: CreditPlace::Under, caption, ..Picture::default() };
        let attrs = ElementAttrs { rect: Rect::new(100.0, 100.0, 200.0, 200.0), rotation: 30.0, ..Default::default() };
        presentation.push_element(&slide, attrs, ElementKind::Picture(PictureBox { picture, ..Default::default() }));
        let spelled = spelled_out(&presentation, None);
        let turned = &spelled.slides()[0].elements[0];
        let ElementKind::Group(group) = &turned.kind else { panic!("{turned:?}") };
        // The group is turned as a whole, and what is in it stands upright in it, one under the other.
        assert_eq!((turned.attrs.rotation, group.elements.len()), (30.0, 3));
        for pair in group.elements.windows(2) {
            let (over, under) = (&pair[0].attrs, &pair[1].attrs);
            assert_eq!((over.rotation, under.rotation), (0.0, 0.0));
            assert!(under.rect.y >= over.rect.y + over.rect.height - 1e-9, "{over:?} {under:?}");
        }
    }
}
