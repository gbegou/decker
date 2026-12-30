//! What a window receives of an open presentation: the values that travel.
//!
//! They play the parts of the document's [`Delta`](crate::Delta) and
//! [`Shown`](crate::Shown): a [`SlideDelta`] after every change, with the pages of the
//! slides that changed; a [`SlideShown`] when only the selection moved.

use std::borrow::Cow;

use serde::Serialize;
use ts_rs::TS;

use decker_doc::Diagnostic;
use decker_doc::{usual_of_slides, Audience, EVERYTHING};
use decker_slides::edit::Selection;
use decker_slides::{slides_in, ElementId, Output, Presentation, Rect, Size, SlideId, SlidesPdf};
use decker_text::{CharStyle, InlineKind};
use decker_typeset::slides::Pages;
use decker_typeset::{Caret, Spot};

use super::spell::SlideMisspellings;
use crate::view::PageView;

/// The page of one slide, as a window draws it.
#[derive(Debug, Clone, PartialEq, Serialize, TS, schemars::JsonSchema)]
pub struct SlidePage {
    /// The slide it shows.
    pub slide: SlideId,
    /// The page: its rank is the slide's rank, its size the slide's.
    pub page: PageView,
}

/// A slide with builds, in the pieces a window plays its clicks with: laid one over the
/// other in this order, they make the slide (see `decker_typeset::slides`, "layers").
#[derive(Debug, Clone, PartialEq, Serialize, TS, schemars::JsonSchema)]
pub struct SlideLayers {
    /// The slide.
    pub slide: SlideId,
    /// Its layers, the first at the back.
    pub layers: Vec<SlideLayer>,
}

/// One layer of a slide: an element that changes, or what does not.
#[derive(Debug, Clone, PartialEq, Serialize, TS, schemars::JsonSchema)]
pub struct SlideLayer {
    /// The element that changes: the window places, rotates and fades its picture. `None`
    /// for a picture of the whole slide (what does not change, the notes).
    pub element: Option<ElementId>,
    /// The room around the element in its pictures, on each side, in points; 0 for a
    /// picture of the whole slide.
    pub margin: f64,
    /// Its pictures, in the order of their clicks: at least one.
    pub pictures: Vec<LayerPicture>,
}

/// What a layer draws from a click on, until its next picture.
#[derive(Debug, Clone, PartialEq, Serialize, TS, schemars::JsonSchema)]
pub struct LayerPicture {
    /// The first click it is shown at.
    pub from: u32,
    /// The size of what it shows, in points, without the margin.
    pub size: Size,
    /// The picture, as SVG, with nothing behind it.
    pub svg: String,
}

/// Where an element is on the page of its slide: what the canvas needs to draw the
/// frame of what is selected and to find what a click is on. (The typesetter's
/// [`decker_typeset::slides::Frame`], in a form that travels.)
#[derive(Debug, Clone, Copy, PartialEq, Serialize, TS, schemars::JsonSchema)]
pub struct ElementFrame {
    /// The element.
    pub element: ElementId,
    /// The group it is in; `None` for an element of the slide itself. A click on the
    /// slide selects a group whole.
    pub group: Option<ElementId>,
    /// Its rectangle on the page, in points from the top left corner, before it is
    /// rotated.
    pub rect: Rect,
    /// How far it is rotated clockwise about the center of `rect`, in degrees.
    pub rotation: f64,
}

impl From<decker_typeset::slides::Frame> for ElementFrame {
    fn from(frame: decker_typeset::slides::Frame) -> ElementFrame {
        ElementFrame { element: frame.element, group: frame.group, rect: frame.rect, rotation: frame.rotation }
    }
}

/// What is selected, and what the canvas draws of it.
#[derive(Debug, Clone, PartialEq, Serialize, TS, schemars::JsonSchema)]
pub struct SlideShown {
    /// The revision of the presentation this is about.
    pub revision: u64,
    /// What is selected.
    pub selection: Selection,
    /// The slide shown on the canvas: the one the selection is on, or the first of
    /// those chosen in the sorter; `None` when nothing is selected, or a layout or a
    /// theme is being edited.
    pub slide: Option<SlideId>,
    /// The frames of the elements of that slide, back to front (see
    /// [`decker_typeset::slides::frames`]): every element, those in groups after their
    /// group. While a layout or a theme is edited, the frames of its elements (see
    /// [`decker_typeset::slides::design_frames`]).
    pub frames: Vec<ElementFrame>,
    /// What to draw of a caret or of selected text, when the selection is in a text of
    /// an element of that slide; `None` otherwise.
    pub text: Option<TextShown>,
}

/// What a window draws of a selection in the text of an element: the caret, the boxes
/// behind the selected letters, the style typing takes.
///
/// The caret and the boxes are in points of the page **as if the element were not
/// rotated**: a window draws them rotated with the element, by the rotation of its frame
/// about the center of the frame (see [`ElementFrame`]).
#[derive(Debug, Clone, PartialEq, Serialize, TS, schemars::JsonSchema)]
pub struct TextShown {
    /// The element the text is in.
    pub element: ElementId,
    /// Where the caret stands, when the place is on the page as last typeset.
    pub caret: Option<Caret>,
    /// The boxes to paint behind the selected text, one a line.
    pub boxes: Vec<Spot>,
    /// The character style at the selection: that of its first letter, or the one
    /// typing would take at a bare caret. A toolbar shows it (bold is on).
    pub style: CharStyle,
    /// The atom that is selected, when the selection is exactly one (a formula, a
    /// citation, an acronym, a note): a window shows its panel, as for a document.
    pub atom: Option<InlineKind>,
}

/// What a window needs to show the presentation as it is now, after what it showed
/// before.
#[derive(Debug, Clone, PartialEq, Serialize, TS, schemars::JsonSchema)]
pub struct SlideDelta {
    /// The revision of the presentation this describes.
    pub revision: u64,
    /// The slides, in order: the page of the slide at rank `i` is page `i`. A window
    /// keeps the pages it has by slide, so a slide moved in the sorter is not sent
    /// again.
    pub slides: Vec<SlideId>,
    /// The pages that differ from those sent before (a new slide, a slide edited, a
    /// slide whose number in a footer changed). The others are still good. A page of a
    /// slide that is no longer in `slides` is dropped.
    pub pages: Vec<SlidePage>,
    /// What is selected after the change, and the frames of the shown slide.
    pub shown: SlideShown,
    /// While a layout or a theme is edited (the selection is in it): its page, as a
    /// slide that uses it and has nothing of its own shows it. Sent with every delta
    /// then; `None` otherwise.
    pub design: Option<PageView>,
    /// The misspelled words of the slides whose words changed since the last delta; `None`
    /// when nothing differs (see [`SlideMisspellings`]).
    pub misspelt: Option<SlideMisspellings>,
    /// Everything there is to say about the presentation, the most serious first. The
    /// whole list each time: it replaces the one before.
    pub diagnostics: Vec<Diagnostic>,
    /// Whether the presentation has changes that are not saved.
    pub modified: bool,
    /// The name of the command the Edit menu offers to undo, if any.
    pub undo: Option<String>,
    /// The name of the command it offers to redo, if any.
    pub redo: Option<String>,
}

/// The pages a PDF of these slides has, and who it is for, which says its edition without a choice; nobody for every
/// slide.
pub(crate) fn typesetting(of: SlidesPdf) -> (Pages, Option<Audience>) {
    match of {
        SlidesPdf::Talk => (Pages::Clicks, Some(Audience::Watches)),
        SlidesPdf::Handout => (Pages::Slides, Some(Audience::Reads)),
        SlidesPdf::Sheets(sheets) => (Pages::Sheets(sheets), Some(Audience::Reads)),
        SlidesPdf::Everything => (Pages::Slides, None),
        SlidesPdf::Notes => (Pages::Notes, Some(Audience::Watches)),
    }
}

/// What a person chooses of a file: an edition, and other values than its own. An edition alone turns into one.
#[derive(Debug, Clone, Copy, Default)]
pub struct CopyOf<'a> {
    /// The id of the edition; `None` or empty for what the kind of file says.
    pub edition: Option<&'a str>,
    /// The file of the values; `None` for that of the edition.
    pub values: Option<&'a str>,
}

impl<'a> From<Option<&'a str>> for CopyOf<'a> {
    fn from(edition: Option<&'a str>) -> CopyOf<'a> {
        CopyOf { edition, values: None }
    }
}

/// What a file of an edition is typeset from.
pub(crate) struct Printed<'a> {
    /// The presentation, or a copy with the slides of the edition alone.
    pub presentation: Cow<'a, Presentation>,
    /// Its pages.
    pub pages: Pages,
    /// Which slides have pages; `None` for all of them.
    pub output: Option<Output>,
}

/// What a file is typeset from: the slides of an edition, or without one those `of` says, on the pages `of` says.
///
/// # Errors
///
/// A sentence: the presentation has no such edition, or no slide is in it.
pub(crate) fn printed<'a>(
    presentation: &'a Presentation,
    of: SlidesPdf,
    edition: Option<&str>,
) -> Result<Printed<'a>, String> {
    let (pages, audience) = typesetting(of);
    let chosen = edition.filter(|id| !id.is_empty());
    let id = chosen.unwrap_or(audience.map_or(EVERYTHING, usual_of_slides));
    let (mut made, output) = presentation.in_edition(id)?;
    if chosen.is_some() && made.slides().is_empty() {
        return Err(format!("No slide is in the edition \"{id}\"."));
    }
    some_slide(&made, output)?;
    if chosen.is_some() && pages == Pages::Notes && output == Some(Output::Talk) {
        // The notes of the talk have those of the handout's slides between them, which are not in this edition.
        made = Cow::Owned(made.keeping(|slide| slide.attrs.is_in(Output::Talk)));
    }
    Ok(Printed { presentation: made, pages, output })
}

/// Refuses an output without a slide: it would still be one empty page, since Typst always makes one.
fn some_slide(presentation: &Presentation, output: Option<Output>) -> Result<(), String> {
    match output {
        Some(output) if slides_in(presentation.slides(), output) == 0 => {
            let (name, only) = match output {
                Output::Talk => ("talk", "Talk only"),
                Output::Handout => ("handout", "Handout only"),
            };
            Err(format!("No slide is in the {name}. Set Show in to Talk and handout, or {only}, for a slide."))
        }
        _ => Ok(()),
    }
}
