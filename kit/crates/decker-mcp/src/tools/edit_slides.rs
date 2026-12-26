//! The tool that edits a presentation: what it takes. How each edit is made is in
//! `slide_edits.rs`.
//!
//! As for a document, the edits of one call become one step of undo, or none is made. A slide
//! and an element are described by the fields `read` shows them with, which are those of the
//! file, so that anything a slide can be can be asked for.

use std::collections::BTreeMap;

use decker_host::OpenedKind;
use decker_slides::Presentation;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Map, Value};

use super::edited::{step_name, Edited, Touched};
use super::slide_edits::drafted;
use super::{Effect, Tool};
use crate::consent::Caller;
use crate::desk::Desk;
use crate::outcome::{refuse, Answer, Outcome};
use crate::schema;

/// The fields of a slide or an element, given by name.
pub(super) type Fields = Map<String, Value>;

/// The arguments of `edit_presentation`.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Editing {
    /// The path of the presentation.
    document: String,
    /// A few words that say what this does, for the person's Edit menu: "Split slide 4".
    label: String,
    /// The edits, made in this order. All are made, or none.
    edits: Vec<SlideEdit>,
    /// Whether to show the edits as changes the person accepts or rejects, instead of making
    /// them: edits of slides, layouts and themes. They build on what was proposed before: read that with
    /// `proposed`.
    #[serde(default)]
    propose: bool,
}

/// One edit.
#[derive(Deserialize, JsonSchema)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub(super) enum SlideEdit {
    /// Adds a slide.
    AddSlide {
        /// The id of the slide it goes after; 0 for the start; left out for the end.
        #[serde(default)]
        after: Option<u64>,
        /// The name of its layout, which gives it text boxes to fill (`open_document` lists
        /// the layouts). Left out: that of the slide before.
        #[serde(default)]
        layout: Option<String>,
        /// The texts of those boxes, by the name of the placeholder (`title`, `subtitle`,
        /// `body1`…): Markdown, one paragraph per line, `- ` starts a bullet.
        #[serde(default)]
        fill: BTreeMap<String, String>,
        /// Other elements to put on it, as for `add_elements`.
        #[serde(default)]
        elements: Vec<Fields>,
        /// Fields of the slide, as for `change_slide`: `notes`, `section`, `transition`…
        #[serde(default)]
        set: Fields,
    },
    /// Adds a copy of a slide after it.
    DuplicateSlide {
        /// The id of the slide.
        slide: u64,
    },
    /// Changes a slide: its layout, its speaker notes, its section, where it is shown.
    ChangeSlide {
        /// The id of the slide.
        slide: u64,
        /// The fields to change; `null` puts one back to usual.
        set: Fields,
    },
    /// Removes slides.
    RemoveSlides {
        /// The ids of the slides.
        slides: Vec<u64>,
    },
    /// Moves slides, which stay in the order given.
    MoveSlides {
        /// The ids of the slides.
        slides: Vec<u64>,
        /// The id of the slide they go after; 0 for the start; left out for the end.
        #[serde(default)]
        after: Option<u64>,
    },
    /// Adds elements to a slide: text boxes, pictures, shapes, tables, formulas.
    AddElements {
        /// The id of the slide.
        slide: u64,
        /// The elements, from the back to the front. Each has a `type` and a `rect`: `[x, y,
        /// width, height]` in points from the top left corner. A color is `#rrggbb` or one of the
        /// theme: `text`, `background`, `accent`, `quiet`, `color1` to `color5`; `accent/40` is seen at
        /// 40%, `accent to #ffffff at 90` is a gradient.
        elements: Vec<Fields>,
        /// Whether they go behind what is there.
        #[serde(default)]
        behind: bool,
    },
    /// Changes an element: where it is, its text, its formatting, the clicks it appears at.
    ChangeElement {
        /// The id of the element.
        element: u64,
        /// The fields to change, those of `add_elements`; `null` puts one back to usual.
        set: Fields,
    },
    /// Removes elements.
    RemoveElements {
        /// The ids of the elements.
        elements: Vec<u64>,
    },
    /// Moves elements in front of the others or behind them, or to another slide.
    MoveElements {
        /// The ids of the elements.
        elements: Vec<u64>,
        /// The id of the slide to move them to; left out to stay.
        #[serde(default)]
        slide: Option<u64>,
        /// Whether they go behind the others instead of in front.
        #[serde(default)]
        behind: bool,
    },
    /// Makes one element of several, moved and built together.
    Group {
        /// The ids of the elements, all on one slide.
        elements: Vec<u64>,
    },
    /// Puts the elements of a group back on the slide.
    Ungroup {
        /// The id of the group.
        element: u64,
    },
    /// Replaces words in the texts, the formulas and the notes.
    ReplaceText {
        /// The words as `read` shows them, Markdown included.
        find: String,
        /// What takes their place.
        with: String,
        /// The id of the slide or the element to look in; left out for all.
        #[serde(default, rename = "in")]
        inside: Option<u64>,
        /// Whether to replace every place. Without it the words must be in one place only.
        #[serde(default)]
        all: bool,
    },
    /// Changes the title block, the size of the slides, the Typst preamble.
    ChangePresentation {
        /// The fields to change.
        set: Fields,
    },
    /// Changes the formatting all the slides of a layout or a theme share.
    ChangeDesign {
        /// The name of the layout or the theme.
        name: String,
        /// The fields to change, as `list_references` with `layouts` shows them.
        set: Fields,
    },
}

/// The tool.
pub(super) fn tool() -> Tool {
    let one = "/properties/edits/items/oneOf";
    Tool::new(
        "edit_presentation",
        "Edit presentation",
        Effect::Changes,
        "Changes a presentation: adds, changes, moves and removes slides and what is on them, builds (what appears at \
         each click, part by part with `reveal`), speaker notes, the formatting. One call is one step the person can undo. Slides are 960 × 540 points \
         unless `open_document` says otherwise. Answers with the ids of what changed; look at it with `render`.",
        edit,
    )
    .answering::<Edited>()
    // Each choice is where it is in the list above. The fields are described where they are
    // used most; the other places refer to them in words.
    .describing(&format!("{one}/2/properties/set"), schema::slide())
    .describing(&format!("{one}/5/properties/elements/items"), schema::usual_element())
    .describing(&format!("{one}/12/properties/set"), schema::head())
}

/// Makes the edits of a call.
fn edit(desk: &Desk, caller: &Caller, asked: Editing) -> Answer {
    let opened = desk.find(caller, &asked.document)?;
    if opened.kind != OpenedKind::Presentation {
        return Err(refuse("This is a document: use `edit_document`."));
    }
    if asked.edits.is_empty() {
        return Err(refuse("There is no edit in `edits`."));
    }
    let propose = asked.propose || caller.propose;
    let (step, author) = (step_name(caller, &asked.label), caller.name.clone());
    let edited = desk.change_presentation(opened.session, move |open| {
        let propose = propose || open.presentation().meta.track_changes;
        let before = if propose { open.presentation().as_proposed().0 } else { open.presentation().clone() };
        let draft = drafted(&before, open.companions().acronyms(), asked.edits)?;
        let compared = compared(&before, draft.presentation());
        let changed = open.take_draft(&step, draft, &author, propose).map_err(|error| error.to_string())?;
        let edited = Edited { step, proposed: propose, ..compared };
        Ok((changed.then_some(edited), changed))
    })?;
    let Some(edited) = edited else {
        let next = "Nothing changed: the presentation was so already.".to_string();
        return Ok(Outcome::data(&Edited { next, ..Edited::default() }));
    };
    Ok(Outcome::data(&edited.finished(desk, &opened)?))
}

/// What differs between two states of a presentation, by the ids of slides and elements. The
/// elements of a slide that was added are listed, since the assistant does not know their ids;
/// those of one that was removed are not.
pub(super) fn compared(before: &Presentation, after: &Presentation) -> Edited {
    let mut edited = Edited::default();
    for (index, slide) in after.slides().iter().enumerate() {
        let old = before.slide(slide.id);
        let what = format!("slide {}: {}", index + 1, slide.title());
        match old {
            None => edited.added.push(Touched { id: slide.id.0, what }),
            Some(old) if old.attrs != slide.attrs || old.notes != slide.notes => {
                edited.changed.push(Touched { id: slide.id.0, what });
            }
            Some(_) => {}
        }
        for element in &slide.elements {
            let touched = Touched {
                id: element.id.0,
                what: format!("on slide {}: {} \"{}\"", index + 1, element.kind.word(), element.label()),
            };
            match before.element(element.id) {
                None => edited.added.push(touched),
                Some(old) if old != element => edited.changed.push(touched),
                Some(_) => {}
            }
        }
        let gone = old.into_iter().flat_map(|old| &old.elements).filter(|old| after.element(old.id).is_none());
        edited.removed.extend(gone.map(|element| element.id.0));
    }
    let gone = before.slides().iter().filter(|slide| after.slide(slide.id).is_none());
    edited.removed.extend(gone.map(|slide| slide.id.0));
    edited
}
