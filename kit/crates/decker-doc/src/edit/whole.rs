//! Commands on what applies to the whole document: its title block and its layout.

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
        self.commit("Change the title block", vec![Operation::SetMetadata { meta: Box::new(meta) }], None)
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
    /// None today; the `Result` is that of every command.
    pub fn set_layout(&mut self, layout: Layout) -> Result<Change, EditError> {
        self.commit("Change the layout", vec![Operation::SetLayout { layout: Box::new(layout) }], None)
    }
}
