//! Commands on what applies to the whole document: its title block and its layout.
//!
//! Each gives the new value whole rather than the field that changed, so that undo has one thing to
//! put back, and so that a new option needs no command of its own.

use decker_layout::Layout;

use super::{Change, EditError, Editor};
use crate::meta::Metadata;
use crate::operation::Operation;

impl Editor<'_> {
    /// Replaces the title block (title, authors, abstract, language…).
    ///
    /// The change is made at once, whether or not changes are tracked: it is what the panel of the document does. See
    /// [`Editor::propose_metadata`].
    ///
    /// # Errors
    ///
    /// None today; the `Result` is that of every command.
    pub fn set_metadata(&mut self, meta: Metadata) -> Result<Change, EditError> {
        self.commit("Change title block", vec![Operation::SetMetadata { meta: Box::new(meta) }], None)
    }

    /// Replaces the title block as somebody whose changes are tracked: what a reader sees of it (title, abstract,
    /// authors, date, keywords) waits to be accepted, as a [`crate::Difference`]. The rest changes at once, and so does
    /// everything when changes are not tracked.
    ///
    /// ```
    /// use decker_doc::edit::{Command, Decision, Editor, Scope, Stamp};
    /// use decker_doc::{Document, Metadata};
    ///
    /// let mut document = Document::new();
    /// document.meta = Metadata { date: "May".into(), track_changes: true, ..Metadata::default() };
    /// let wanted = Metadata { date: "June".into(), language: "fr".into(), ..document.meta.clone() };
    /// let mut editor = Editor::new(&mut document, Stamp::default());
    /// editor.propose_metadata(wanted)?;
    /// editor.run(Command::Decide { scope: Scope::Difference(1), decision: Decision::Accept })?;
    /// assert_eq!((document.meta.date.as_str(), document.meta.language.as_str()), ("June", "fr"));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    ///
    /// # Errors
    ///
    /// None today; the `Result` is that of every command.
    pub fn propose_metadata(&mut self, meta: Metadata) -> Result<Change, EditError> {
        if !self.tracking() {
            return self.set_metadata(meta);
        }
        let mut wanted = self.document.clone();
        let (now, lines) = self.document.proposed_lines(&meta, &self.stamp);
        wanted.meta = now;
        wanted.add_differences(lines);
        self.rewrite_as("Change title block", &wanted)
    }

    /// Starts or stops recording edits as tracked changes.
    ///
    /// The setting is kept in the document (see [`Metadata::track_changes`]), so this is
    /// a change of the document like another: it is undone, and saved.
    ///
    /// ```
    /// use decker_doc::edit::{Editor, Stamp};
    /// use decker_doc::Document;
    ///
    /// let mut document = Document::new();
    /// Editor::new(&mut document, Stamp::default()).set_tracking(true)?;
    /// assert!(document.meta.track_changes);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    ///
    /// # Errors
    ///
    /// None today; the `Result` is that of every command.
    pub fn set_tracking(&mut self, on: bool) -> Result<Change, EditError> {
        let meta = Metadata { track_changes: on, ..self.document.meta.clone() };
        let name = if on { "Track changes" } else { "Stop tracking changes" };
        self.commit(name, vec![Operation::SetMetadata { meta: Box::new(meta) }], None)
    }

    /// Has the numbers wait until somebody asks for them, or follow each edit again (see
    /// [`Metadata::numbers_on_demand`]). A change of the document like another, as
    /// [`Editor::set_tracking`].
    ///
    /// # Errors
    ///
    /// None today; the `Result` is that of every command.
    pub fn set_numbers_on_demand(&mut self, on: bool) -> Result<Change, EditError> {
        let meta = Metadata { numbers_on_demand: on, ..self.document.meta.clone() };
        let name = if on { "Number on demand" } else { "Number while typing" };
        self.commit(name, vec![Operation::SetMetadata { meta: Box::new(meta) }], None)
    }

    /// Replaces the layout. To change one option, copy the layout of the document, change
    /// the option, and give the copy:
    ///
    /// ```
    /// use decker_doc::edit::{Editor, Stamp};
    /// use decker_doc::Document;
    ///
    /// let mut document = Document::new();
    /// let mut layout = document.layout.clone();
    /// layout.page.columns = 2;
    /// let change = Editor::new(&mut document, Stamp::default()).set_layout(layout)?;
    /// assert_eq!(document.layout.page.columns, 2);
    ///
    /// // Like every command, it gives what undoes it.
    /// document.apply_all(change.undo)?;
    /// assert_eq!(document.layout.page.columns, 1);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    ///
    /// # Errors
    ///
    /// [`EditError::Layout`] when a page could not be made with it: the text has size 0, or the
    /// margins leave no room for it.
    pub fn set_layout(&mut self, mut layout: Layout) -> Result<Change, EditError> {
        // A layout made from a base, or by a program, has nothing of what decker does not know in the file.
        if layout.unread.is_empty() {
            layout.unread = self.document.layout.unread.clone();
        }
        let refused = layout.clone().keep_within_limits(&self.document.layout);
        if let Some(refused) = refused.into_iter().next() {
            return Err(EditError::Layout(refused.fault));
        }
        self.commit("Change layout", vec![Operation::SetLayout { layout: Box::new(layout) }], None)
    }
}
