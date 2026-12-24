//! Operations: every change to a presentation, as data, with its inverse.
//!
//! As in a document, there are few operations, on purpose: each does one simple thing
//! and knows how to undo it. What a person does (aligning elements, grouping them, adding
//! a slide from a layout) is a short list of these, built by the commands of the `edit`
//! module. How each is applied is in `apply.rs`.

use decker_doc::Metadata;
use decker_text::{Text, TextError};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::element::{Element, ElementAttrs, ElementId, ElementKind, Part};
use crate::presentation::{Container, Presentation, Settings};
use crate::review::Review;
use crate::slide::{Slide, SlideAttrs, SlideId};
use crate::theme::{Layout, Theme};

/// One change to a presentation.
///
/// Operations travel to a window (and back) as JSON, so that a window can follow what
/// changed: `{"type": "RemoveSlide", "value": {"slide": 3}}`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(tag = "type", content = "value")]
pub enum Operation {
    /// Adds a slide at a rank. The slide and its elements come with their ids, which
    /// nothing in the presentation may have: use [`Presentation::new_slide`] and
    /// [`Presentation::new_element`] to make them.
    InsertSlide {
        /// The rank the slide takes, from 0.
        index: usize,
        /// The slide.
        slide: Slide,
    },
    /// Takes a slide out, with its elements.
    RemoveSlide {
        /// The slide.
        slide: SlideId,
    },
    /// Moves a slide to another rank.
    MoveSlide {
        /// The slide.
        slide: SlideId,
        /// The rank it has after the move.
        to: usize,
    },
    /// Gives a slide new attributes: its layout, its section, its background…
    SetSlideAttrs {
        /// The slide.
        slide: SlideId,
        /// Its new attributes.
        attrs: SlideAttrs,
    },
    /// Puts `with` in place of the range `start..end` of the speaker notes of a slide.
    ReplaceNotes {
        /// The slide.
        slide: SlideId,
        /// The offset where the range starts.
        start: usize,
        /// The offset where it ends.
        end: usize,
        /// What takes its place.
        with: Text,
    },
    /// Adds an element to a container at a rank. The element, and those inside it, come
    /// with ids nothing in the presentation has.
    InsertElement {
        /// The slide, group, layout or theme it goes into.
        container: Container,
        /// The rank it takes there, from 0 (at the back).
        index: usize,
        /// The element.
        element: Element,
    },
    /// Takes an element out, with what is inside it.
    RemoveElement {
        /// The element.
        element: ElementId,
    },
    /// Moves an element to a rank of a container: in front of or behind others, into or
    /// out of a group, to another slide. Its rectangle is kept as it is: a command that
    /// moves an element into a group gives it its new rectangle with
    /// [`Operation::SetElementAttrs`].
    MoveElement {
        /// The element.
        element: ElementId,
        /// Where it goes.
        container: Container,
        /// The rank it has there after the move.
        index: usize,
    },
    /// Gives an element new attributes: its rectangle (moving and resizing are this), its
    /// rotation, its name, its builds.
    SetElementAttrs {
        /// The element.
        element: ElementId,
        /// Its new attributes.
        attrs: ElementAttrs,
    },
    /// Gives an element a new content: another kind, or the same with other values (the
    /// fill of a shape, the source of a formula, the rows of a table). The elements a
    /// group holds cannot change this way, only their content: they are added, removed
    /// and moved by the operations above, which keep their ids unique.
    SetKind {
        /// The element.
        element: ElementId,
        /// Its new content.
        kind: ElementKind,
    },
    /// Puts `with` in place of the range `start..end` of a text of an element. All typing
    /// is this (see [`decker_text::Text::replace`]).
    ReplaceText {
        /// The element.
        element: ElementId,
        /// Which of its texts.
        part: Part,
        /// The offset where the range starts.
        start: usize,
        /// The offset where it ends.
        end: usize,
        /// What takes its place.
        with: Text,
    },
    /// Adds a layout at a rank. Its name must be free (no layout or theme has it) and its
    /// elements must have new ids.
    InsertLayout {
        /// The rank it takes.
        index: usize,
        /// The layout.
        layout: Layout,
    },
    /// Takes a layout out. The slides that use it keep its name, and are drawn without it.
    RemoveLayout {
        /// Its name.
        name: String,
    },
    /// Replaces a layout: its placeholders, its style, its name. The elements it holds stay
    /// the same ones (see [`Operation::SetKind`]); their content may change.
    SetLayout {
        /// The name it has now.
        name: String,
        /// What takes its place.
        layout: Layout,
    },
    /// Adds a theme at a rank, as [`Operation::InsertLayout`] does a layout.
    InsertTheme {
        /// The rank it takes.
        index: usize,
        /// The theme.
        theme: Theme,
    },
    /// Takes a theme out. The layouts that belong to it keep its name.
    RemoveTheme {
        /// Its name.
        name: String,
    },
    /// Replaces a theme, as [`Operation::SetLayout`] does a layout.
    SetTheme {
        /// The name it has now.
        name: String,
        /// What takes its place.
        theme: Theme,
    },
    /// Replaces the title block.
    SetMetadata {
        /// The new title block, in a `Box` (behind a pointer) because it is large, and an
        /// enum is as big as its biggest variant.
        meta: Box<Metadata>,
    },
    /// Replaces the settings: the size of the slides, the preamble, the citation style.
    SetSettings {
        /// The new settings.
        settings: Settings,
    },
    /// Replaces the comments and the proposed changes.
    SetReview {
        /// All of them, in a `Box` as the title block is.
        review: Box<Review>,
    },
}

/// Why an operation cannot be applied. The presentation is then unchanged.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum OperationError {
    /// No slide has this id.
    #[error("the presentation has no slide {0:?}")]
    NoSlide(SlideId),
    /// No element has this id.
    #[error("the presentation has no element {0:?}")]
    NoElement(ElementId),
    /// The container does not exist, or is an element that is not a group.
    #[error("the presentation has no container {0:?}")]
    NoContainer(Container),
    /// No layout has this name.
    #[error("Could not find the layout {0:?} in this presentation.")]
    NoLayout(String),
    /// No theme has this name.
    #[error("Could not find the theme {0:?} in this presentation.")]
    NoTheme(String),
    /// The element has no such text.
    #[error("element {element:?} has no text {part:?}")]
    NoPart {
        /// The element.
        element: ElementId,
        /// The part asked for.
        part: Part,
    },
    /// The range is not inside the text.
    ///
    /// `#[from]` lets `?` turn a [`TextError`] into this error by itself.
    #[error(transparent)]
    Text(#[from] TextError),
    /// A slide to insert has the id of a slide of the presentation.
    #[error("the presentation already has a slide {0:?}")]
    SlideExists(SlideId),
    /// An element to insert has the id of an element of the presentation, or of another
    /// element inserted with it.
    #[error("the presentation already has an element {0:?}")]
    ElementExists(ElementId),
    /// A layout or a theme would take a name that a layout or a theme has.
    #[error("A layout or a theme named {0:?} already exists. Choose another name.")]
    NameTaken(String),
    /// A rank is past the end of its list.
    #[error("the rank {index} is past the end of a list of {length}")]
    NoRank {
        /// The rank asked for.
        index: usize,
        /// The number of items in the list.
        length: usize,
    },
    /// An element would go inside itself, or inside a group it holds.
    #[error("element {0:?} cannot go inside itself")]
    IntoItself(ElementId),
    /// A new content would change which elements a group, a layout or a theme holds.
    #[error("the elements held by {0} would change; add, remove or move them instead")]
    ElementsChanged(String),
}

impl Presentation {
    /// Applies an operation and gives its inverse: the operation that, applied next,
    /// brings the presentation back exactly as it was.
    ///
    /// ```
    /// use decker_slides::{Container, ElementAttrs, ElementKind, Operation, Presentation, Rect, SlideAttrs};
    /// use decker_slides::{TextBody, TextBox};
    ///
    /// let mut presentation = Presentation::new();
    /// let slide = presentation.push_slide(SlideAttrs::default());
    /// let kind = ElementKind::Text(TextBox { body: TextBody::plain(&["Tides"]), ..TextBox::default() });
    /// let element = presentation.push_element(&Container::Slide(slide), ElementAttrs::default(), kind).unwrap();
    /// let before = presentation.clone();
    ///
    /// // Moving the text box is giving it a new rectangle.
    /// let mut attrs = presentation.element(element).unwrap().attrs.clone();
    /// attrs.rect = Rect::new(100.0, 50.0, 400.0, 80.0);
    /// let undo = presentation.apply(Operation::SetElementAttrs { element, attrs })?;
    /// assert_eq!(presentation.element(element).unwrap().attrs.rect.x, 100.0);
    ///
    /// presentation.apply(undo)?;
    /// assert_eq!(presentation, before);
    /// # Ok::<(), decker_slides::OperationError>(())
    /// ```
    ///
    /// # Errors
    ///
    /// An [`OperationError`] when the operation names something the presentation does not
    /// have, or would break a rule of the model (two elements with one id, an element
    /// inside itself); nothing is changed then.
    pub fn apply(&mut self, operation: Operation) -> Result<Operation, OperationError> {
        match operation {
            Operation::InsertSlide { index, slide } => self.insert_slide(index, slide),
            Operation::RemoveSlide { slide } => self.remove_slide(slide),
            Operation::MoveSlide { slide, to } => self.move_slide(slide, to),
            Operation::SetSlideAttrs { slide, attrs } => self.set_slide_attrs(slide, attrs),
            Operation::ReplaceNotes { slide, start, end, with } => self.replace_notes(slide, start, end, with),
            Operation::InsertElement { container, index, element } => self.insert_element(container, index, element),
            Operation::RemoveElement { element } => self.remove_element(element),
            Operation::MoveElement { element, container, index } => self.move_element(element, container, index),
            Operation::SetElementAttrs { element, attrs } => self.set_element_attrs(element, attrs),
            Operation::SetKind { element, kind } => self.set_kind(element, kind),
            Operation::ReplaceText { element, part, start, end, with } => {
                self.replace_text(element, part, start, end, with)
            }
            Operation::InsertLayout { index, layout } => self.insert_layout(index, layout),
            Operation::RemoveLayout { name } => self.remove_layout(&name),
            Operation::SetLayout { name, layout } => self.set_layout(&name, layout),
            Operation::InsertTheme { index, theme } => self.insert_theme(index, theme),
            Operation::RemoveTheme { name } => self.remove_theme(&name),
            Operation::SetTheme { name, theme } => self.set_theme(&name, theme),
            Operation::SetMetadata { meta } => {
                let old = std::mem::replace(&mut self.meta, *meta);
                Ok(Operation::SetMetadata { meta: Box::new(old) })
            }
            Operation::SetSettings { settings } => {
                // `replace` puts the new value in and hands back the old one.
                let old = std::mem::replace(&mut self.settings, settings);
                Ok(Operation::SetSettings { settings: old })
            }
            Operation::SetReview { review } => {
                self.keep_above(review.largest_id());
                let old = std::mem::replace(&mut self.review, *review);
                Ok(Operation::SetReview { review: Box::new(old) })
            }
        }
    }
}

/// What a person does in one go: a few operations with a name, undone together.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct Transaction {
    /// What the action is called in the Edit menu: "Align left", "Group".
    pub name: String,
    /// The operations, in the order they are applied.
    pub operations: Vec<Operation>,
}

impl Presentation {
    /// Applies the operations of a transaction, all or none, and gives the transaction
    /// that undoes it.
    ///
    /// # Errors
    ///
    /// The error of the first operation that cannot be applied. Those applied before it
    /// are undone: the presentation is unchanged.
    pub fn apply_all(&mut self, transaction: Transaction) -> Result<Transaction, OperationError> {
        let mut inverses = Vec::with_capacity(transaction.operations.len());
        for operation in transaction.operations {
            match self.apply(operation) {
                Ok(inverse) => inverses.push(inverse),
                Err(error) => {
                    self.undo(inverses);
                    return Err(error);
                }
            }
        }
        // To undo, the inverses are applied last first.
        inverses.reverse();
        Ok(Transaction { name: transaction.name, operations: inverses })
    }

    /// Applies inverses, the last one first, to take back operations just applied.
    fn undo(&mut self, inverses: Vec<Operation>) {
        for inverse in inverses.into_iter().rev() {
            // An inverse names exactly what its operation left behind, so it applies. If
            // it ever did not, stopping here loses less than going on.
            if self.apply(inverse).is_err() {
                debug_assert!(false, "the inverse of an applied operation did not apply");
                return;
            }
        }
    }
}

/// The ids of some elements and of all the elements inside them, sorted: to compare what
/// two lists hold.
pub(crate) fn ids_of(elements: &[Element]) -> Vec<ElementId> {
    let mut ids: Vec<ElementId> = elements.iter().flat_map(Element::ids).collect();
    ids.sort_unstable();
    ids
}
