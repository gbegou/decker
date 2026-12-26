//! Typing, deleting and character styles: commands inside one text.
//!
//! All of them end as one operation, `ReplaceText`: a text is put in place of a stretch. This is
//! where tracking is decided for them: with it on, the old words stay, marked as deleted, and the
//! new ones come after, marked as inserted. The page sends the same command either way, and so does
//! a script.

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

    /// Changes the character style of a stretch: bold on, a color, a link…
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
        let whole = self.text(span.block, &span.part)?;
        let old = whole.slice(span.start..span.end)?;
        if !self.tracking() {
            return Ok(text);
        }
        let date = self.date_after(&whole.slice(span.start.saturating_sub(1)..span.start)?).to_string();
        let mut with = old.deleted_by(&self.stamp.author, &self.stamp.date);
        with.append(text.inserted_by(&self.stamp.author, &date));
        Ok(with)
    }

    /// The date of what is typed after `before`: that of the insertion it goes on with, when the
    /// same person made it the same day. The clock moves while a sentence is typed, and the file
    /// would otherwise have a change for every second.
    fn date_after<'a>(&'a self, before: &'a Text) -> &'a str {
        let day = |date: &str| date.split('T').next().map(str::to_string);
        let continued = before.inlines().last().and_then(|inline| inline.revision.as_ref()).filter(|last| {
            last.change == decker_text::Change::Inserted
                && last.author == self.stamp.author
                && day(&last.date) == day(&self.stamp.date)
        });
        continued.map_or(&self.stamp.date, |last| &last.date)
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
