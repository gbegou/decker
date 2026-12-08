//! Typing, deleting and character styles: commands inside one text.

use decker_text::{StyleChange, Text};

use crate::document::Position;
use crate::operation::Operation;

use super::{Change, EditError, Editor, Span};

impl Editor<'_> {
    /// Types or pastes a text at a position.
    ///
    /// # Errors
    ///
    /// [`EditError`] if the position is not in the document.
    pub fn insert(&mut self, at: &Position, text: Text) -> Result<Change, EditError> {
        self.replace(&Span::at(at), text)
    }

    /// Puts a text in place of a stretch: typing over a selection. The caret goes after
    /// the new text.
    ///
    /// When changes are tracked, the stretch stays, marked as deleted, and the new text
    /// follows it, marked as inserted.
    ///
    /// # Errors
    ///
    /// [`EditError`] if the stretch is not in the document.
    pub fn replace(&mut self, span: &Span, text: Text) -> Result<Change, EditError> {
        let with = self.replacement(span, text)?;
        let caret = span.position(span.start + with.len());
        self.put("Typing", span, with, caret)
    }

    /// Deletes a stretch. The caret goes where it started.
    ///
    /// When changes are tracked, the stretch stays, marked as deleted; what its own
    /// author had just inserted goes away for good.
    ///
    /// # Errors
    ///
    /// [`EditError`] if the stretch is not in the document.
    pub fn delete(&mut self, span: &Span) -> Result<Change, EditError> {
        let with = self.replacement(span, Text::new())?;
        self.put("Delete", span, with, span.position(span.start))
    }

    /// Changes the character style of a stretch: bold on, a colour, a link…
    ///
    /// # Errors
    ///
    /// [`EditError`] if the stretch is not in the document.
    pub fn restyle(&mut self, span: &Span, change: &StyleChange) -> Result<Change, EditError> {
        let with = self.text(span.block, &span.part)?.restyled(span.start..span.end, change)?;
        let operation = replace_text(span, with);
        self.commit("Format", vec![operation], None)
    }

    /// What takes the place of a stretch when `text` is typed over it: the text alone,
    /// or, when changes are tracked, what is left of the stretch marked as deleted and
    /// then the text marked as inserted.
    pub(super) fn replacement(&self, span: &Span, text: Text) -> Result<Text, EditError> {
        let old = self.text(span.block, &span.part)?.slice(span.start..span.end)?;
        if !self.tracking() {
            return Ok(text);
        }
        let mut with = old.deleted_by(&self.stamp.author, &self.stamp.date);
        with.append(text.inserted_by(&self.stamp.author, &self.stamp.date));
        Ok(with)
    }

    /// Puts a text in place of a stretch, as one command.
    fn put(&mut self, name: &str, span: &Span, with: Text, caret: Position) -> Result<Change, EditError> {
        self.commit(name, vec![replace_text(span, with)], Some(caret))
    }
}

/// The operation that puts a text in place of a stretch.
pub(super) fn replace_text(span: &Span, with: Text) -> Operation {
    Operation::ReplaceText { block: span.block, part: span.part.clone(), start: span.start, end: span.end, with }
}
