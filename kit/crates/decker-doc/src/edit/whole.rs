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
    /// Changes of the title block are not tracked: they are seen by comparing versions.
    ///
    /// # Errors
    ///
    /// None today; the `Result` is that of every command.
    pub fn set_metadata(&mut self, meta: Metadata) -> Result<Change, EditError> {
        self.commit("Change title block", vec![Operation::SetMetadata { meta: Box::new(meta) }], None)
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
