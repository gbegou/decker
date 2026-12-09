//! Editing commands: what a person does to a presentation, as transactions.
//!
//! An [`Operation`](crate::Operation) is a small, exact change; a command is what a
//! button or a menu asks for: "align these to the left", "group them", "a new slide with
//! this layout". A command looks at the presentation and works out the operations, as a
//! [`Transaction`] with a name for the Edit menu. It does not apply them: the caller does,
//! with [`Presentation::apply_all`], which gives back the transaction that undoes it. A
//! session keeps that one for "Undo".
//!
//! | File | Commands |
//! |---|---|
//! | `arrange.rs` | moving and resizing several elements, aligning, spreading out, mirroring, the order from back to front |
//! | `group.rs` | grouping and ungrouping |
//! | `slides.rs` | a new slide from a layout, a copy of a slide, changing the layout of slides, renaming a layout |
//! | `text.rs` | styling a stretch of text |
//!
//! The commands that make new slides or elements take the presentation lent for changing
//! (`&mut`): it gives the new ids. They change nothing else in it.
//!
//! ```
//! use decker_slides::edit::{self, Alignment};
//! use decker_slides::{Container, ElementAttrs, ElementKind, Formula, Presentation, Rect, SlideAttrs};
//!
//! let mut presentation = Presentation::new();
//! let slide = presentation.push_slide(SlideAttrs::default());
//! let mut add = |x: f64, width: f64| {
//!     let attrs = ElementAttrs { rect: Rect::new(x, x, width, 20.0), ..ElementAttrs::default() };
//!     presentation.push_element(&Container::Slide(slide), attrs, ElementKind::Formula(Formula::default())).unwrap()
//! };
//! let (narrow, wide) = (add(100.0, 50.0), add(300.0, 200.0));
//!
//! let right = edit::align(&presentation, &[narrow, wide], Alignment::Right)?;
//! let undo = presentation.apply_all(right)?;
//! assert_eq!(presentation.element(narrow).unwrap().attrs.rect.x, 450.0);
//!
//! presentation.apply_all(undo)?;
//! assert_eq!(presentation.element(narrow).unwrap().attrs.rect.x, 100.0);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

mod arrange;
mod group;
mod slides;
mod text;

use crate::element::{Element, ElementId};
use crate::operation::{OperationError, Transaction};
use crate::presentation::{Container, Presentation};
use crate::slide::SlideId;

pub use arrange::{align, distribute, mirror, place, reorder, Alignment, Order};
pub use group::{group, ungroup};
pub use slides::{add_slide, duplicate_slide, rename_layout, use_layout};
pub use text::restyle;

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
    #[error("the presentation has no layout {0:?}")]
    NoLayout(String),
    /// The elements are not all in the same place (one slide, one group).
    #[error("the elements are not all on the same slide or in the same group")]
    Apart,
    /// The command needs more elements than were given.
    #[error("this needs at least {0} elements")]
    TooFew(usize),
    /// The element is not a group.
    #[error("element {0:?} is not a group")]
    NotAGroup(ElementId),
    /// An operation the command needs cannot be made (a text that has no such part).
    #[error(transparent)]
    Operation(#[from] OperationError),
}

/// What commands that act on several elements need: the elements, in the order of their
/// container (back to front), and that container.
///
/// `'a` (a "lifetime") says that the selection holds elements lent by the presentation,
/// and cannot outlive it. It stays inside this module.
struct Selection<'a> {
    /// Where the elements are.
    container: Container,
    /// The elements with their rank in the container, back to front.
    elements: Vec<(usize, &'a Element)>,
}

impl<'a> Selection<'a> {
    /// The elements of the given ids, which must all be in one container, and be at
    /// least `needed`. An id given twice counts once.
    fn of(presentation: &'a Presentation, ids: &[ElementId], needed: usize) -> Result<Selection<'a>, EditError> {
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
        Ok(Selection { container, elements })
    }
}

/// A transaction of a name.
fn transaction(name: &str, operations: Vec<crate::operation::Operation>) -> Transaction {
    Transaction { name: name.to_string(), operations }
}
