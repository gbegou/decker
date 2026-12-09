//! Commands on the text of elements.
//!
//! Typing and deleting are one [`Operation::ReplaceText`] each, which a window sends
//! as it is. What needs working out is here.

use decker_text::StyleChange;

use super::{transaction, EditError};
use crate::element::{ElementId, Part};
use crate::operation::{Operation, OperationError, Transaction};
use crate::presentation::Presentation;

/// Changes the style of a stretch of a text: bold, a colour, a link…
///
/// # Errors
///
/// [`EditError::NoElement`] for an unknown element, [`EditError::Operation`] when it has
/// no such text or the stretch is not inside it.
pub fn restyle(
    presentation: &Presentation,
    element: ElementId,
    part: &Part,
    start: usize,
    end: usize,
    change: &StyleChange,
) -> Result<Transaction, EditError> {
    let found = presentation.element(element).ok_or(EditError::NoElement(element))?;
    let text = found.kind.text(part).ok_or_else(|| OperationError::NoPart { element, part: part.clone() })?;
    let restyled = text.restyled(start..end, change).map_err(OperationError::from)?;
    let replace = Operation::ReplaceText { element, part: part.clone(), start, end, with: restyled };
    Ok(transaction("Format", vec![replace]))
}
