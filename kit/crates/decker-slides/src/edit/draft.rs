//! Several changes worked out one after the other, then made as one command.
//!
//! The same as a document's (`decker_doc::edit::Draft`): a program that asks for many
//! changes in one go makes them first on a copy, where each sees the ones before it; when
//! every one went well, [`Editor::make`] makes them on the presentation as one step of undo.

use super::{Change, EditError, Editor, Selection};
use crate::operation::{Operation, OperationError, Transaction};
use crate::presentation::Presentation;

/// A copy of a presentation that is being changed, with the operations made on it so far.
///
/// ```
/// use decker_slides::edit::{add_slide, Draft, Editor, Selection, Stamp};
/// use decker_slides::Presentation;
///
/// let mut presentation = Presentation::new();
/// let mut draft = Draft::of(&presentation);
/// let first = draft.run(|copy| add_slide(copy, 0, None))?;
/// draft.run(|copy| add_slide(copy, 1, None))?;
/// assert!(presentation.slides().is_empty(), "nothing is changed yet");
///
/// let mut editor = Editor::new(&mut presentation, Stamp::default());
/// let change = editor.make("Two slides", draft, &Selection::Nothing)?;
/// assert_eq!((presentation.slides().len(), presentation.slides()[0].id), (2, first));
/// presentation.apply_all(change.undo)?;
/// assert!(presentation.slides().is_empty());
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone)]
pub struct Draft {
    /// The copy, as the operations left it.
    presentation: Presentation,
    /// The operations made, in order.
    operations: Vec<Operation>,
}

impl Draft {
    /// A draft that starts as the presentation is.
    pub fn of(presentation: &Presentation) -> Draft {
        Draft { presentation: presentation.clone(), operations: Vec::new() }
    }

    /// The presentation as the draft has it now.
    pub fn presentation(&self) -> &Presentation {
        &self.presentation
    }

    /// Whether nothing was done yet.
    pub fn is_empty(&self) -> bool {
        self.operations.is_empty()
    }

    /// Makes one change on the copy.
    ///
    /// # Errors
    ///
    /// [`OperationError`] when it does not apply; the draft is then as it was.
    pub fn apply(&mut self, operation: Operation) -> Result<(), OperationError> {
        self.presentation.apply(operation.clone())?;
        self.operations.push(operation);
        Ok(())
    }

    /// Lends the copy to a function that works out a transaction (as [`super::add_slide`]
    /// and the others do: they take ids from it and change nothing else), then makes the
    /// transaction on the copy. Gives what the function gave beside it.
    ///
    /// # Errors
    ///
    /// What the function refuses, or [`EditError::Operation`].
    pub fn run<T>(
        &mut self,
        work: impl FnOnce(&mut Presentation) -> Result<(Transaction, T), EditError>,
    ) -> Result<T, EditError> {
        let (transaction, given) = work(&mut self.presentation)?;
        for operation in transaction.operations {
            self.apply(operation)?;
        }
        Ok(given)
    }

    /// Lends the copy to a function that takes ids from it (one that reads a new element,
    /// see [`crate::format::new_element`]).
    pub fn with_ids<T>(&mut self, work: impl FnOnce(&mut Presentation) -> T) -> T {
        work(&mut self.presentation)
    }
}

impl Editor<'_> {
    /// Makes the changes of a draft of this presentation, as one command called `name`. The
    /// selection after is `selection`, less what is gone.
    ///
    /// # Errors
    ///
    /// [`EditError`] when the presentation is no longer the one the draft was made of and an
    /// operation does not apply; nothing is changed then.
    pub fn make(&mut self, name: &str, draft: Draft, selection: &Selection) -> Result<Change, EditError> {
        self.commit(super::transaction(name, draft.operations), selection.clone())
    }
}
