//! An open document: everything the session keeps about one, and what can be asked of
//! it.
//!
//! [`OpenDocument`] is the session without its thread: plain calls, one after the
//! other. All the logic is here so that it can be tested, and read, without thinking
//! about threads; `worker.rs` only carries messages to it.
//!
//! The document has a **revision number** that goes up by one with every change. What
//! is sent to a window carries the revision it shows ([`Delta::revision`]), so that a
//! window never draws something older over something newer.

use serde::{Deserialize, Serialize};
use std::path::Path;
use std::time::{Duration, Instant, SystemTime};
use ts_rs::TS;

use decker_doc::edit::{Command, EditError, Editor, Stamp};
use decker_doc::{Diagnostic, Document, Position};
use decker_typeset::{Engine, Moment, PdfError};

use crate::check::{check, Checked};
use crate::companions::Companions;
use crate::count::{count, Counts};
use crate::folder::{Folder, FolderError};
use crate::history::{History, Stepped};
use crate::library::Library;
use crate::notation_library::NotationLibrary;
use crate::settings::Settings;
use crate::spelling_document::{Misspellings, Spelling};
use crate::view::{PageView, View};

mod apply;
mod assistant;
mod bibliography;
mod input;
mod library;
mod notations;
mod script;
mod source;
mod spell;

pub use bibliography::{BibChange, BibliographyError, WorkChanged};
pub use input::{Copied, Input, Key, Selection, Shown};
pub use notations::{NotationsChanged, NotationsError};
pub use source::SourceError;
pub use spell::Squiggle;

/// Typing goes on as one step of undo until the person stops for this long.
pub(crate) const TYPING_PAUSE: Duration = Duration::from_secs(2);

/// What a command, an undo or a redo did.
#[derive(Debug, Clone, PartialEq, Serialize, TS, schemars::JsonSchema)]
pub struct Done {
    /// The revision of the document after it.
    pub revision: u64,
    /// Where the caret goes; `None` leaves the selection where it was.
    pub caret: Option<Position>,
}

/// What a window needs to show the document as it is now, after what it showed before.
#[derive(Debug, Clone, PartialEq, Serialize, TS, schemars::JsonSchema)]
pub struct Delta {
    /// The revision of the document this describes.
    pub revision: u64,
    /// How many pages there are.
    pub page_count: usize,
    /// The pages that differ from those sent before. The others are still good.
    pub pages: Vec<PageView>,
    /// Everything there is to say about the document, the most serious first. The
    /// whole list each time: it replaces the one before.
    pub diagnostics: Vec<Diagnostic>,
    /// How long the document is.
    pub counts: Counts,
    /// Whether the document has changes that are not saved.
    pub modified: bool,
    /// The name of the command the Edit menu offers to undo, if any.
    pub undo: Option<String>,
    /// The name of the command it offers to redo, if any.
    pub redo: Option<String>,
    /// The misspelt words of the blocks whose words changed since the last delta; `None`
    /// when nothing differs (see [`Misspellings`]).
    pub misspelt: Option<Misspellings>,
}

/// What happened to the files of the document outside decker (another program wrote
/// them, a synchronised folder brought a newer copy).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub enum Outside {
    /// Nothing.
    Nothing,
    /// The notations or a bibliography file changed: they were read again.
    Companions,
    /// The text changed and the open document had no unsaved change: it was read again.
    Reloaded,
    /// The text changed and the open document has unsaved changes: the person must
    /// choose which to keep. Nothing was read.
    Conflict,
}

/// The last typing command: what the next one may continue.
#[derive(Debug)]
struct Typing {
    /// Where it left the caret.
    caret: Option<Position>,
    /// When it was made.
    at: Instant,
}

/// A document that is open: its content, its files, its history, its pages.
#[derive(Debug)]
pub struct OpenDocument {
    /// Where it lives.
    folder: Folder,
    /// The document.
    document: Document,
    /// Its notations and bibliography.
    companions: Companions,
    /// What can be undone and redone.
    history: History,
    /// Its pages.
    view: View,
    /// The name tracked changes and comments are signed with.
    author: String,
    /// The number of the present state: up by one with every change.
    revision: u64,
    /// The revision that is in the file.
    saved: u64,
    /// The revision that is in the recovery copy.
    kept: u64,
    /// The last command, when it was typing.
    typing: Option<Typing>,
    /// What is selected.
    selection: Selection,
    /// How far from the left of the page the up and down arrows aim, while they are
    /// being pressed.
    column: Option<f64>,
    /// When each file was last written, as last seen: the text, the notations, then
    /// the bibliography files.
    seen: Vec<Option<SystemTime>>,
    /// The spell checking: what was found, and what the window was told.
    spelling: Spelling,
    /// The person's master library of works, as last read.
    library: Library,
    /// The step a script has open: the depth of the history when it began, and its name
    /// (see `script.rs`).
    step: Option<(usize, String)>,
    /// The person's master notations file, as last read.
    notation_library: NotationLibrary,
}

impl OpenDocument {
    /// Changes the name that signs the tracked changes and the comments made from now
    /// on. Those already made keep the name they were made under.
    pub fn set_author(&mut self, author: &str) {
        self.author = author.to_string();
    }

    /// Opens the document at a path (its folder, or its file). `author` signs tracked
    /// changes and comments.
    ///
    /// Also gives the text of a recovery copy, when the last run left one: the caller
    /// asks the person, then calls [`OpenDocument::use_recovery`] or
    /// [`OpenDocument::forget_recovery`].
    ///
    /// # Errors
    ///
    /// [`FolderError`] when the document cannot be read.
    pub fn open(path: &Path, author: &str) -> Result<(OpenDocument, Option<String>), FolderError> {
        let folder = Folder::at(path);
        let mut companions = Companions::of(&folder);
        let document = folder.read(&companions.acronyms())?;
        companions.read_bibliography(&folder, &document.meta.bibliography);
        let recovery = folder.recovery();
        let spelling = Spelling::new(folder.path());
        let mut open = OpenDocument {
            folder,
            document,
            companions,
            history: History::default(),
            view: View::default(),
            author: author.to_string(),
            revision: 0,
            saved: 0,
            kept: 0,
            typing: None,
            selection: Selection::Nothing,
            column: None,
            seen: Vec::new(),
            spelling,
            library: Library::new(Settings::standard()),
            step: None,
            notation_library: NotationLibrary::new(Settings::standard()),
        };
        open.seen = open.stamps();
        Ok((open, recovery))
    }

    /// The document.
    pub fn document(&self) -> &Document {
        &self.document
    }

    /// Its notations and bibliography.
    pub fn companions(&self) -> &Companions {
        &self.companions
    }

    /// Its pages, as last typeset.
    pub fn view(&self) -> &View {
        &self.view
    }

    /// Its pages, to change what is remembered of them.
    pub fn view_mut(&mut self) -> &mut View {
        &mut self.view
    }

    /// Where it lives.
    pub fn folder(&self) -> &Folder {
        &self.folder
    }

    /// The number of its present state.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// Whether it has changes that are not saved.
    pub fn is_modified(&self) -> bool {
        self.revision != self.saved
    }

    /// Runs an editing command. `before` is where the caret is: undoing puts it back.
    ///
    /// # Errors
    ///
    /// [`EditError`] when the command does not apply; the document is then unchanged.
    pub fn run(&mut self, command: Command, before: Option<Position>) -> Result<Done, EditError> {
        let typing = command.is_typing();
        // Typing continues the step before when it follows it at once and in place.
        let continues =
            typing && self.typing.as_ref().is_some_and(|last| last.caret == before && last.at.elapsed() < TYPING_PAUSE);
        let stamp = Stamp { author: self.author.clone(), date: crate::clock::now() };
        let change = Editor::new(&mut self.document, stamp).run(command)?;
        self.history.did(change.undo, before, continues);
        let done = self.changed(change.caret);
        // After `changed`, which ends a run of typing: this command starts or continues
        // one.
        self.typing = typing.then(|| Typing { caret: done.caret.clone(), at: Instant::now() });
        Ok(done)
    }

    /// Undoes the last command. `caret` is where the caret is now. `None` when there
    /// is nothing to undo.
    ///
    /// # Errors
    ///
    /// See [`History::undo`].
    pub fn undo(&mut self, caret: Option<Position>) -> Result<Option<Done>, EditError> {
        let stepped = self.history.undo(&mut self.document, caret)?;
        self.stepped(stepped)
    }

    /// Does again the last command undone.
    ///
    /// # Errors
    ///
    /// See [`History::redo`].
    pub fn redo(&mut self, caret: Option<Position>) -> Result<Option<Done>, EditError> {
        let stepped = self.history.redo(&mut self.document, caret)?;
        self.stepped(stepped)
    }

    /// What follows an undo or a redo that went well: a file it changed is written, and
    /// the document is noted as changed.
    fn stepped(&mut self, stepped: Option<Stepped>) -> Result<Option<Done>, EditError> {
        let Some(stepped) = stepped else { return Ok(None) };
        self.after_step(&stepped)?;
        Ok(Some(self.changed(stepped.caret)))
    }

    /// Notes that the document changed.
    fn changed(&mut self, caret: Option<Position>) -> Done {
        self.revision += 1;
        // An undo or another command ends a run of typing; `run` starts one again when
        // the command is typing.
        self.typing = None;
        // The list of bibliography files is part of the title block: a command may
        // have changed it.
        let named = self.companions.bibliography.iter().map(|bibliography| &bibliography.name);
        if !named.eq(&self.document.meta.bibliography) {
            self.companions.read_bibliography(&self.folder, &self.document.meta.bibliography);
            self.seen = self.stamps();
        }
        Done { revision: self.revision, caret }
    }

    /// Typesets the document as it is now, runs the checks, and gives what a window
    /// needs to show it.
    pub fn refresh(&mut self, engine: &Engine) -> Delta {
        let files = self.companions.files(&self.folder);
        let mut options = self.companions.options(&self.document.meta.language);
        let named = decker_layout::resolve(&self.document.layout, &self.document.meta.language).typst_template;
        options.template = self.companions.template(&self.folder, &named);
        let (pages, typeset_said) = self.view.refresh(engine, &self.document, &files, &options);
        let checked = Checked { document: &self.document, companions: &self.companions, folder: Some(&self.folder) };
        let mut diagnostics: Vec<Diagnostic> = self.companions.diagnostics().cloned().collect();
        diagnostics.extend(typeset_said);
        diagnostics.extend(check(&checked));
        // A stable sort keeps the order of the document among equals.
        diagnostics.sort_by_key(|one| one.severity);
        Delta {
            revision: self.revision,
            page_count: self.view.page_count(),
            pages,
            diagnostics,
            counts: count(&self.document),
            modified: self.is_modified(),
            undo: self.history.undo_name().map(str::to_string),
            redo: self.history.redo_name().map(str::to_string),
            misspelt: self.spelling.report(&self.document, &self.companions),
        }
    }

    /// The document as PDF, from the pages as last typeset (so call
    /// [`OpenDocument::refresh`] first), in the PDF standard its layout asks for.
    /// `None` when there are no pages: nothing was typeset yet, or Typst refused the
    /// document.
    pub fn pdf(&self) -> Option<Result<Vec<u8>, PdfError>> {
        let compiled = self.view.compiled()?;
        Some(compiled.pdf(&self.document.layout.output.pdf_standard, Moment::now()))
    }

    /// Saves the document.
    ///
    /// # Errors
    ///
    /// [`FolderError`] when the file cannot be written; the document stays modified.
    pub fn save(&mut self) -> Result<(), FolderError> {
        self.folder.save(&self.document)?;
        self.saved = self.revision;
        self.kept = self.revision;
        self.seen = self.stamps();
        Ok(())
    }

    /// Writes the recovery copy, if the document changed since the last one. Meant to
    /// be called now and then.
    ///
    /// # Errors
    ///
    /// [`FolderError`] when the copy cannot be written.
    pub fn keep_recovery(&mut self) -> Result<(), FolderError> {
        if self.is_modified() && self.kept != self.revision {
            self.folder.keep_recovery(&self.document)?;
            self.kept = self.revision;
        }
        Ok(())
    }

    /// Takes the text of a recovery copy as the document: the work the last run did not
    /// save. The document is then modified, and the copy stays until it is saved.
    ///
    /// # Errors
    ///
    /// [`FolderError::Format`] when the copy cannot be read; the document is unchanged.
    pub fn use_recovery(&mut self, text: &str) -> Result<(), FolderError> {
        let recovered = self.folder.parse(text, &self.companions.acronyms())?;
        self.replace(recovered);
        Ok(())
    }

    /// Drops the recovery copy: the person chose the saved file.
    pub fn forget_recovery(&self) {
        self.folder.forget_recovery();
    }

    /// Looks whether the files changed outside decker, and reads again what can be
    /// read without losing work. Meant to be called now and then.
    pub fn look_outside(&mut self) -> Outside {
        let now = self.stamps();
        if now == self.seen {
            return Outside::Nothing;
        }
        // The first stamp is that of the text; the others are the companions'.
        let text_changed = now.first() != self.seen.first();
        if text_changed && self.is_modified() {
            // What was seen is left as it was: the conflict is reported again until a
            // save or a reload settles it.
            return Outside::Conflict;
        }
        if text_changed && self.reload().is_ok() {
            return Outside::Reloaded;
        }
        self.companions.read_notations(&self.folder);
        self.companions.read_bibliography(&self.folder, &self.document.meta.bibliography);
        self.seen = now;
        Outside::Companions
    }

    /// Reads the document and its companions again from the files, dropping unsaved
    /// changes and the undo history.
    ///
    /// # Errors
    ///
    /// [`FolderError`] when the file cannot be read; the open document is unchanged.
    pub fn reload(&mut self) -> Result<(), FolderError> {
        let mut companions = Companions::of(&self.folder);
        let document = self.folder.read(&companions.acronyms())?;
        companions.read_bibliography(&self.folder, &document.meta.bibliography);
        self.companions = companions;
        self.spelling.read_lists();
        self.replace(document);
        self.saved = self.revision;
        self.kept = self.revision;
        self.seen = self.stamps();
        Ok(())
    }

    /// Puts another document in the place of the open one. The undo history is about
    /// the old one and is dropped.
    fn replace(&mut self, document: Document) {
        self.document = document;
        self.history = History::default();
        self.typing = None;
        self.revision += 1;
    }

    /// When each file was last written: the text, the notations, the bibliography
    /// files.
    fn stamps(&self) -> Vec<Option<SystemTime>> {
        self.folder.stamps(&self.document.meta.bibliography)
    }
}
