//! The notations of an open presentation: listed, changed and sent to the person's library, as those of
//! a document are (`open/notations.rs`, which works out each change of the file).
//!
//! A change is a step of undo: the file is written at once, and the step remembers what it held. A new
//! name for a notation changes the formulas, the texts and the notes that use it in the same step.

use std::collections::HashSet;

use decker_science::notations::{NotationSource, NOTATIONS_FILE};
use decker_slides::edit::{Command, EditError, NewElement};
use decker_slides::{ElementKind, Formula};
use decker_text::{InlineKind, Text};

use super::OpenPresentation;
use crate::history::FileEdit;
use crate::library::LibraryChanged;
use crate::notation_library::{NotationLibraryChange, NotationLibraryView};
use crate::notations::{notations_of_slides, uses_in_slides, NotationChange, Notations};
use crate::open::notations::{apply, insertion_of, Applied, Context, NotationsChanged, NotationsError};
use crate::open::Done;
use crate::settings::LibraryKind;

impl OpenPresentation {
    /// The notations and acronyms of the presentation, with where the slides use them.
    pub fn notations(&self) -> Notations {
        notations_of_slides(&self.presentation, self.companions.notations.as_ref(), Some(&self.notation_library))
    }

    /// The person's notation library for the panel: read again when `reload` is asked, and when the
    /// setting changed; else as last read.
    pub fn notation_library_view(&mut self, reload: bool) -> NotationLibraryView {
        let mine = self.companions.notations.as_ref();
        self.notation_library.view(reload, mine, &self.presentation.meta.language)
    }

    /// Sends entries of the presentation to the notation library. Not a step of undo.
    ///
    /// # Errors
    ///
    /// A sentence saying why it could not be done. The file is then as it was.
    pub fn change_notation_library(&mut self, change: NotationLibraryChange) -> Result<LibraryChanged, String> {
        let text = self.folder.read_beside(NOTATIONS_FILE).map_err(|error| error.to_string())?;
        let mine = NotationSource::parse(text.as_deref().unwrap_or(""));
        self.notation_library.change(change, &mine)
    }

    /// Chooses a library file, or clears the setting (`path` is `None`), and reads it.
    ///
    /// # Errors
    ///
    /// A sentence saying why the setting could not be saved.
    pub fn choose_library(&mut self, kind: LibraryKind, path: Option<&str>) -> Result<LibraryChanged, String> {
        match kind {
            LibraryKind::Bibliography => self.library.choose(path)?,
            LibraryKind::Notations => self.notation_library.choose(path)?,
            LibraryKind::Pictures => return Err(crate::open::NOT_FROM_HERE.to_string()),
        }
        Ok(LibraryChanged { count: 0 })
    }

    /// Changes the notations: the file is written, the uses of a renamed entry follow, and
    /// all of it is one step of undo.
    ///
    /// # Errors
    ///
    /// [`NotationsError`]: the change is not acceptable, or the file cannot be read or
    /// written. The file and the presentation are then unchanged.
    pub fn change_notations(&mut self, change: NotationChange) -> Result<NotationsChanged, NotationsError> {
        let before = self.folder.read_beside(NOTATIONS_FILE)?;
        let mut source = NotationSource::parse(before.as_deref().unwrap_or(""));
        let mine = self.companions.notations.as_ref();
        let uses = |known: &HashSet<String>| uses_in_slides(&self.presentation, known);
        let context = Context::of(&change, mine, &mut self.notation_library, uses);
        let applied = apply(&mut source, change, &context)?;
        let after = source.text().to_string();
        let kept = before.as_deref().unwrap_or("") == after;
        if kept && applied.renamed.is_none() && applied.insert.is_none() {
            return Ok(applied.told(Done { revision: self.revision, caret: None }));
        }
        if !kept {
            self.folder.write_beside(NOTATIONS_FILE, Some(&after))?;
            self.read_notations_again();
        }
        self.typing = None;
        let (depth, selection) = (self.history.depth(), self.selection.clone());
        if !kept {
            let edit = FileEdit::of_text(NOTATIONS_FILE, before.clone(), after);
            self.history.did_file(applied.name, selection, edit);
        }
        if let Err(error) = self.commands_for_notations(&applied) {
            // The file goes back as it was: the step did not happen.
            self.history.join_since(depth, applied.name);
            if self.history.depth() > depth {
                self.undo()?;
                self.history.forget_redo();
            }
            return Err(error.into());
        }
        self.history.join_since(depth, applied.name);
        self.changed();
        Ok(applied.told(Done { revision: self.revision, caret: None }))
    }

    /// The changes of the slides that go with the file: the uses of a renamed entry, and the entry put
    /// where the person is.
    fn commands_for_notations(&mut self, applied: &Applied) -> Result<(), EditError> {
        if let Some((from, to)) = &applied.renamed {
            self.run(Command::RenameNotation { from: from.clone(), to: to.clone() })?;
        }
        if let Some(name) = &applied.insert {
            let text = insertion_of(name, self.companions.notations.as_ref());
            if !self.put(text)? {
                return Err(EditError::Unfit("Place the cursor in a text of a slide first."));
            }
        }
        Ok(())
    }

    /// Reads the notations again: the file was just written here.
    pub(super) fn read_notations_again(&mut self) {
        self.companions.read_notations(&self.folder);
        // An element Typst refused may have needed one of them.
        self.view.forget_failed();
        self.files_changed();
        self.seen = self.stamps();
    }

    /// Puts a formula where no text is typed in: at the end of the formula selected, else in a box of
    /// its own on the slide shown.
    pub(super) fn put_formula(&mut self, source: &str) -> Result<bool, EditError> {
        if let [one] = self.selection.element_ids()[..] {
            let element = self.presentation.element(one);
            if let Some(ElementKind::Formula(formula)) = element.map(|element| &element.kind) {
                let source = format!("{} {source}", formula.source.trim_end()).trim_start().to_string();
                let formula = Formula { source, ..formula.clone() };
                self.run(Command::ChangeElement(Box::new(ElementKind::Formula(formula))))?;
                return Ok(true);
            }
        }
        if self.selection.container(&self.presentation).is_none() {
            return Ok(false);
        }
        self.run(Command::InsertElement { what: NewElement::Formula { source: source.to_string() }, rect: None })?;
        Ok(true)
    }
}

/// The formula a text is, when it is nothing else.
pub(super) fn formula_alone(text: &Text) -> Option<&str> {
    match text.inlines() {
        [one] => match &one.kind {
            InlineKind::Math(math) => Some(&math.source),
            _ => None,
        },
        _ => None,
    }
}
