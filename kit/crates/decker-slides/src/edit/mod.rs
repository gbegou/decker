//! Editing commands: what a person does to a presentation, as transactions.
//!
//! An [`crate::Operation`] is a small, exact change; a command is what a key,
//! a button or a menu asks for: "align these to the left", "group them", "type this
//! here", "a new slide with this layout". This module is the same as the editing layer
//! of a document (`decker_doc::edit`): whoever knows one knows the other.
//!
//! - [`Editor`] holds the presentation for the time of a few commands. Each command is a
//!   method that looks at the presentation and at the [`Selection`], works out the
//!   operations, applies them together and gives back a [`Change`]: what was done, the
//!   transaction that undoes it, and what is selected after.
//! - [`Command`] is the same list as data, for a window to send: [`Editor::run`] takes
//!   a command and the selection it applies to.
//! - [`Selection`] is what is selected: slides in the sorter, elements on a slide, or a
//!   caret or a stretch in a text of an element.
//!
//! Most commands act on the selection: `Delete` deletes the slides, the elements or the
//! text selected; `Align` aligns the elements selected; `InsertRow` adds a row to the
//! table selected (or that the caret is in). A command carries only what the selection
//! cannot say: the rectangles of a drag, the text typed, the name of a layout.
//!
//! The commands are grouped in files by what they act on:
//!
//! | File | Commands |
//! |---|---|
//! | `elements.rs` | moving, resizing, rotating, nudging, aligning, grouping, deleting and duplicating elements; what an inspector changes |
//! | `insert.rs` | a new element of each kind, with a rectangle that suits it |
//! | `clipboard.rs` | copy, cut and paste of slides, elements and text |
//! | `typing.rs` | typing and deleting in a text, paragraphs split and joined, character styles |
//! | `find.rs` | words found in the slides and the notes, and replaced |
//! | `notations.rs` | a notation renamed wherever it is used |
//! | `paragraphs.rs` | the alignment, bullet, size and font of paragraphs |
//! | `tables.rs` | rows, columns, merged cells, colors of cells |
//! | `builds.rs` | the build steps of an element |
//! | `sorter.rs` | adding, removing, moving and changing slides; their layout; their notes |
//! | `design.rs` | layouts, themes, the settings, the title block |
//! | `resize.rs` | another size for the slides |
//! | `draft.rs` | several changes made as one command |
//! | `rewrite.rs` | the presentation made another one, from its edited source |
//!
//! Under them are functions that only work out a [`Transaction`] without applying it
//! (`arrange.rs`, `group.rs`, `slides.rs`, `text.rs`): [`align`], [`group()`],
//! [`add_slide`] and the like. A program that builds a presentation may call them
//! directly; the [`Editor`] calls them too.
//!
//! ```
//! use decker_slides::edit::{Command, Editor, NewElement, Selection, Stamp};
//! use decker_slides::{Container, ElementKind, Presentation, SlideAttrs};
//! use decker_text::Text;
//!
//! let mut presentation = Presentation::new();
//! let slide = presentation.push_slide(SlideAttrs::default());
//! let before = presentation.clone();
//! let mut editor = Editor::new(&mut presentation, Stamp::default());
//!
//! // A new text box: the caret is put in it, ready for typing.
//! let on_slide = Selection::on(Container::Slide(slide));
//! let added = editor.run(Command::InsertElement { what: NewElement::Text, rect: None }, &on_slide)?;
//! let typed = editor.run(Command::Insert(Text::plain("Tides")), &added.selection)?;
//! assert_eq!(presentation.slides()[0].title(), "Tides");
//!
//! // Undoing is applying the transactions given back, the last first.
//! presentation.apply_all(typed.undo)?;
//! presentation.apply_all(added.undo)?;
//! assert_eq!(presentation, before);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

mod arrange;
mod builds;
mod clipboard;
mod command;
mod crop;
mod design;
mod draft;
mod elements;
mod fields;
mod find;
mod follow;
mod group;
mod insert;
mod notations;
mod painter;
mod paragraphs;
mod pasted;
mod patch;
mod path;
mod pictures;
mod preset;
mod repeated;
mod resize;
mod reuse;
mod review;
mod rewrite;
mod room;
mod selection;
mod slides;
mod sorter;
mod tables;
mod text;
mod typing;

use decker_doc::CommentId;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::element::{Element, ElementId, Part};
use crate::operation::{Operation, OperationError, Transaction};
use crate::presentation::{Container, Presentation};
use crate::review::Stale;
use crate::slide::SlideId;

pub use arrange::{align, align_to_slide, distribute, distribute_on_slide, flip, place, reorder, Alignment, Order};
pub use clipboard::Clipboard;
pub use command::Command;
/// Who is editing and when: the same as a document's (see [`decker_doc::edit::Stamp`]).
pub use decker_doc::edit::Stamp;
pub use design::design_operations;
pub use draft::Draft;
pub use fields::Field;
pub use find::SlideSpan;
pub use group::{group, ungroup};
pub(crate) use insert::usual_place;
pub use insert::NewElement;
pub use paragraphs::ParagraphChange;
pub use patch::{FieldChange, Fielded};
pub use preset::{add_preset_slide, NewSlide};
pub use repeated::repeated_boxes;
pub use review::ReviewCommand;
pub use selection::{Position, Selection};
pub use slides::{add_slide, duplicate_slide, rename_layout, use_layout};
pub(crate) use slides::{placeholder_box, refresh};
pub use sorter::SlideChange;
pub use text::restyle;
pub use typing::stretches;

/// Why a command cannot be done. Nothing is changed then.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum EditError {
    /// No element has this id.
    #[error("the presentation has no element {0:?}")]
    NoElement(ElementId),
    /// No slide has this id.
    #[error("the presentation has no slide {0:?}")]
    NoSlide(SlideId),
    /// No layout (nor theme) has this name.
    #[error("Could not find the layout {0:?} in this presentation.")]
    NoLayout(String),
    /// No theme has this name.
    #[error("Could not find the theme {0:?} in this presentation.")]
    NoTheme(String),
    /// The elements are not all in the same place (one slide, one group).
    #[error("Select elements of the same slide or the same group.")]
    Apart,
    /// The command needs more elements than were given.
    #[error("Select at least {0} elements first.")]
    TooFew(usize),
    /// The element is not a group.
    #[error("element {0:?} is not a group")]
    NotAGroup(ElementId),
    /// An operation the command needs cannot be made (a text that has no such part).
    #[error(transparent)]
    Operation(#[from] OperationError),
    /// What is selected is not what the command acts on: the sentence says what to do.
    #[error("{0}")]
    Unfit(&'static str),
    /// The command splits or joins paragraphs, and the caret is in another text (a cell,
    /// a caption).
    #[error("This command works in the text of a text box or a shape, not in {0:?}.")]
    NotParagraph(Part),
    /// There is no paragraph to join this one with.
    #[error("element {0:?} has no paragraph to join this one with")]
    NothingToJoin(ElementId),
    /// The element is not a table.
    #[error("element {0:?} is not a table")]
    NotATable(ElementId),
    /// The row, the column or the cells named are not in the table.
    #[error("the table {0:?} has no such row, column or cells")]
    OutOfTable(ElementId),
    /// The element has no build step of this rank.
    #[error("element {element:?} has no build step {index}")]
    NoStep {
        /// The element.
        element: ElementId,
        /// The rank asked for.
        index: usize,
    },
    /// The command would leave the presentation without a slide.
    #[error("A presentation needs at least one slide.")]
    LastSlide,
    /// A layout or a theme already has the name.
    #[error("A layout or a theme named {0:?} already exists. Choose another name.")]
    NameTaken(String),
    /// No comment has this id.
    #[error("the presentation has no comment {0:?}")]
    NoComment(CommentId),
    /// A file beside the presentation (its bibliography) cannot be read or written.
    #[error("{0}")]
    File(String),
    /// A proposed change cannot be made any more.
    #[error(transparent)]
    Stale(#[from] Stale),
    /// The clipboard holds nothing.
    #[error("The clipboard is empty.")]
    EmptyClipboard,
}

/// What a command did.
///
/// It travels to a window with the rest: the window follows the operations of `done`,
/// and shows `selection`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct Change {
    /// What was done, as a transaction: applying it to the presentation as it was gives
    /// the presentation as it is. A session keeps it for "Redo", and sends it to a window.
    pub done: Transaction,
    /// The transaction that undoes the command. Applying it gives, in turn, the
    /// transaction that does the command again.
    pub undo: Transaction,
    /// What is selected after the command: the new slide, the elements pasted, the caret
    /// after the text typed. It is the selection given when the command does not move
    /// it, less what the command took away.
    pub selection: Selection,
}

/// Edits a presentation: holds it for the time of a few commands, with who is editing.
///
/// `&'a mut Presentation` is an exclusive loan: while the editor lives, nothing else can
/// read or change the presentation. Make one, call its commands, and let it go.
pub struct Editor<'a> {
    /// The presentation being edited.
    presentation: &'a mut Presentation,
    /// Who is editing, and when: signs comments and proposals.
    stamp: Stamp,
}

impl<'a> Editor<'a> {
    /// An editor of a presentation, for a person at a time.
    pub fn new(presentation: &'a mut Presentation, stamp: Stamp) -> Editor<'a> {
        Editor { presentation, stamp }
    }

    /// Who is editing.
    pub fn stamp(&self) -> &Stamp {
        &self.stamp
    }

    /// The presentation, to read.
    pub fn presentation(&self) -> &Presentation {
        self.presentation
    }

    /// Applies a command's transaction and gives what the command did. The selection
    /// after is `selection`, less what is no longer there.
    fn commit(&mut self, transaction: Transaction, selection: Selection) -> Result<Change, EditError> {
        let done = transaction.clone();
        let undo = self.presentation.apply_all(transaction)?;
        let selection = selection.kept(self.presentation);
        Ok(Change { done, undo, selection })
    }

    /// An element by its id.
    fn element(&self, id: ElementId) -> Result<&Element, EditError> {
        self.presentation.element(id).ok_or(EditError::NoElement(id))
    }
}

/// What commands that act on several elements need: the elements, in the order of their
/// container (back to front), and that container.
///
/// `'a` (a "lifetime") says that it holds elements lent by the presentation, and cannot
/// outlive it. It stays inside this module.
struct Chosen<'a> {
    /// Where the elements are.
    container: Container,
    /// The elements with their rank in the container, back to front.
    elements: Vec<(usize, &'a Element)>,
}

impl<'a> Chosen<'a> {
    /// The elements of the given ids, which must all be in one container, and be at
    /// least `needed`. An id given twice counts once.
    fn of(presentation: &'a Presentation, ids: &[ElementId], needed: usize) -> Result<Chosen<'a>, EditError> {
        let mut container = None;
        let mut elements: Vec<(usize, &Element)> = Vec::new();
        for id in ids {
            let (place, index) = presentation.locate(*id).ok_or(EditError::NoElement(*id))?;
            if container.as_ref().is_some_and(|own| own != &place) {
                return Err(EditError::Apart);
            }
            let element = presentation.element(*id).ok_or(EditError::NoElement(*id))?;
            if !elements.iter().any(|(_, own)| own.id == *id) {
                elements.push((index, element));
            }
            container = Some(place);
        }
        let Some(container) = container else { return Err(EditError::TooFew(needed.max(1))) };
        if elements.len() < needed {
            return Err(EditError::TooFew(needed));
        }
        elements.sort_by_key(|(index, _)| *index);
        Ok(Chosen { container, elements })
    }
}

/// A transaction of a name.
fn transaction(name: &str, operations: Vec<Operation>) -> Transaction {
    Transaction { name: name.to_string(), operations }
}

/// The ids of some elements without those inside another of them: deleting or copying a
/// group takes what it holds along, so its elements must not be taken a second time.
fn outermost(presentation: &Presentation, ids: &[ElementId]) -> Vec<ElementId> {
    let mut kept = Vec::new();
    for id in ids {
        let inside_another = ids
            .iter()
            .any(|other| other != id && presentation.element(*other).is_some_and(|element| element.ids().contains(id)));
        if !inside_another && !kept.contains(id) {
            kept.push(*id);
        }
    }
    kept
}

/// The list a container's elements are placed in at the top: the slide, layout or theme
/// of a group, however deep (a group's own list is placed in fractions of the group).
fn top(presentation: &Presentation, container: &Container) -> Container {
    let mut container = container.clone();
    // Each turn goes one group up; a group that cannot be found ends the climb.
    while let Container::Group(group) = &container {
        match presentation.locate(*group) {
            Some((parent, _)) => container = parent,
            None => break,
        }
    }
    container
}
