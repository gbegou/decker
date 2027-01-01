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
//!
//! This file has what the document is, its opening, its commands and their undoing. The other
//! subjects are more `impl OpenDocument` blocks in files of their own: keys and clicks (`input.rs`),
//! the pages (`pages.rs`), saving (`save.rs`), what someone else does to the files (`outside.rs`),
//! a chapter without the others (`alone.rs`), and so on.

use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};
use ts_rs::TS;

use decker_container::KeptWork;
use decker_doc::edit::{Command, EditError, Editor, Stamp};
use decker_doc::{Document, Position};
use decker_text::CharStyle;
use decker_typeset::{Files, Patience};

use crate::chapter_at::ChapterAt;
use crate::companions::Companions;
use crate::folder::{Folder, FolderError, Written};
use crate::history::{History, Stepped};
use crate::library::Library;
use crate::notation_library::NotationLibrary;
use crate::on_disk::OnDisk;
use crate::places::PLACES_FILE;
use crate::saving::Saving;
use crate::settings::Settings;
use crate::spelling_document::Spelling;
use crate::view::View;
use follow::followed;
use numbers::Waiting;

mod alone;
mod apply;
mod assistant;
mod bank;
mod bibliography;
mod changes;
mod chapters;
mod comparison;
mod editions;
mod follow;
mod found;
mod input;
mod label_marks;
mod labels;
mod last_build;
mod left_at;
mod library;
pub(crate) mod library_pictures;
mod lines;
pub(crate) mod notations;
mod numbers;
mod outside;
mod pages;
mod pdf;
mod receive;
mod samples;
mod save;
mod script;
mod source;
mod spell;
mod stretch;
mod values;
mod variants;

pub(crate) use apply::{apply, Applied, Context as BibContext};
pub use bank::BroughtQuestions;
pub use bibliography::{BibChange, BibEntriesChanged, BibliographyError, OnClash};
pub use changes::FoundChange;
pub use comparison::with_both;
pub use input::{CaptionPlace, Copied, CopiedPart, Input, Key, NotCopied, Selection, Shown, TitlePart};
pub use label_marks::LabelMark;
pub use labels::LabelHints;
pub use left_at::{FoundAgain, LeftAt};
pub(crate) use library::NOT_FROM_HERE;
pub(crate) use notations::{apply as apply_notations, Applied as AppliedNotations, Context as NotationContext};
pub use notations::{NotationsChanged, NotationsError};
pub use pages::{Delta, EchoDelta};
pub use pdf::BuiltPdf;
pub use receive::Keep;
pub use source::SourceError;
pub use spell::Squiggle;
pub use values::{ValueChange, ValueRow, ValuesView};
pub(crate) use variants::VARIANT;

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

/// What happened to the files of the document outside decker (another program wrote
/// them, a synchronized folder brought a newer copy).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub enum Outside {
    /// Nothing.
    Nothing,
    /// The notations or a bibliography file changed: they were read again.
    Companions,
    /// The text changed and the open document had no unsaved change: it was read again.
    Reloaded,
    /// Chapters kept in files of their own changed, and had no unsaved change here: they were
    /// read again. The rest is as it was, unsaved changes included.
    Chapters,
    /// A file changed that has unsaved changes here: the person must choose which to keep.
    /// Nothing was read.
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
    /// The document; the chapter only, when it is open alone.
    document: Document,
    /// What is around a chapter that is open alone (`alone.rs`); `None` for a whole document.
    alone: Option<alone::Alone>,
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
    /// Which state of it is on the disk.
    saving: Saving,
    /// What its files hold.
    disk: OnDisk,
    /// The files of the chapters whose own window left unsaved work, as seen at the opening.
    left_alone: Vec<String>,
    /// The drawings with unsaved work of an earlier run, by the names the figures give them.
    drawings_left: Vec<String>,
    /// The last command, when it was typing.
    typing: Option<Typing>,
    /// What is selected.
    selection: Selection,
    /// The style set at a bare caret (bold, then type), with the caret it was set at: the letters
    /// typed there take it. Forgotten once the caret goes elsewhere.
    caret_style: Option<(Selection, CharStyle)>,
    /// The part of the title block that was clicked last, until something else is done.
    title_part: Option<TitlePart>,
    /// How far from the left of the page the up and down arrows aim, while they are
    /// being pressed.
    column: Option<f64>,
    /// The place the End key went to when it is also where the next line starts (a word is cut there): the caret
    /// is drawn at the end of its line.
    line_end: Option<Position>,
    /// When each file was last written, as last seen: the text, the notations, then
    /// the bibliography files and the chapters.
    seen: Vec<Option<Written>>,
    /// See [`outside::Asked`].
    asked: Option<outside::Asked>,
    /// See [`OpenDocument::chapters_read`].
    chapters_read: Vec<String>,
    /// The spell checking: what was found, and what the window was told.
    spelling: Spelling,
    /// The person's library of entries, as last read.
    library: Library,
    /// The step a script has open: the depth of the history when it began, and its name
    /// (see `script.rs`).
    step: Option<(usize, String)>,
    /// The person's notation library, as last read.
    notation_library: NotationLibrary,
    /// How many times something else than the document changed that its pages show: a drawing
    /// saved, the files read again (see `pages.rs`).
    refreshed: u64,
    /// How many whole typesettings were started.
    runs: u64,
    /// The numbers of the last update, when they wait for one (see `numbers.rs`).
    numbers: Waiting,
    /// How long its own Typst code is waited for, when somebody can be asked.
    patience: Option<Arc<Patience>>,
}

impl OpenDocument {
    /// Says who is asked when the document's own Typst code takes long.
    pub(crate) fn waited_for_by(&mut self, patience: Arc<Patience>) {
        self.patience = Some(patience);
    }

    /// The files Typst may read for this document.
    pub fn files(&self) -> Files {
        let files = self.companions.files_for(&self.folder, self.document.layout.citations.style.trim());
        match &self.patience {
            Some(patience) => files.waited_for_by(Arc::clone(patience)),
            None => files,
        }
    }

    /// Changes the name that signs the tracked changes and the comments made from now
    /// on. Those already made keep the name they were made under.
    pub fn set_author(&mut self, author: &str) {
        self.author = author.to_string();
    }

    /// Opens the document at a path (its folder, or its file). `author` signs tracked
    /// changes and comments. The file of a chapter, `chapters/tank.md`, opens that chapter
    /// alone, with the numbers it has in the document.
    ///
    /// Also gives the text of a recovery copy, when the last run left one: the caller
    /// asks the person, then calls [`OpenDocument::use_recovery`] or
    /// [`OpenDocument::forget_recovery`].
    ///
    /// # Errors
    ///
    /// [`FolderError`] when the document cannot be read.
    pub fn open(path: &Path, author: &str) -> Result<(OpenDocument, Option<String>), FolderError> {
        OpenDocument::open_keeping(path, author, None)
    }

    /// As [`OpenDocument::open`], with the place where this computer keeps unsaved work: the recovery
    /// copies are there, and not beside the document, where a co-author or another computer would
    /// find them. The apps open so.
    ///
    /// # Errors
    ///
    /// The same as [`OpenDocument::open`].
    pub fn open_keeping(
        path: &Path,
        author: &str,
        place: Option<KeptWork>,
    ) -> Result<(OpenDocument, Option<String>), FolderError> {
        let chapter = ChapterAt::of(path);
        let folder = Folder::at(chapter.as_ref().map_or(path, |chapter| &chapter.main));
        let mut companions = Companions::of(&folder);
        let (text, document, disk, alone) = match &chapter {
            Some(chapter) => {
                let read = alone::read(&folder, &companions, &chapter.file)?;
                let text = read.disk.raw(&chapter.file).unwrap_or_default().to_string();
                (text, read.document, read.disk, Some(read.alone))
            }
            None => {
                let (text, mut disk) = OnDisk::read(&folder)?;
                let document = folder.parse(&text, &companions.acronyms())?;
                disk.says(&folder, &document, true, None);
                (text, document, disk, None)
            }
        };
        companions.read_bibliography(&folder, &document.meta.bibliography);
        // The unsaved work of a chapter open alone is kept under the name of its file.
        let kept_as = chapter.map_or_else(|| folder.clone(), |chapter| Folder::at(&chapter.path()));
        // A copy that says the same in the words of decker is no work either.
        let is_same = |copy: &str| match &alone {
            Some(_) => disk.texts(&folder, &document).is_ok_and(|texts| texts.chapters.iter().any(|(_, t)| t == copy)),
            None => decker_doc::format::write(&document).is_ok_and(|written| written == copy),
        };
        let (saving, recovery) = Saving::opened(&kept_as, place, |copy| copy == text || is_same(copy));
        let spelling = Spelling::new(folder.path());
        let mut open = OpenDocument {
            folder,
            document,
            alone,
            companions,
            history: History::default(),
            view: View::default(),
            author: author.to_string(),
            revision: 0,
            saving,
            left_alone: Vec::new(),
            drawings_left: Vec::new(),
            disk,
            typing: None,
            selection: Selection::Nothing,
            caret_style: None,
            title_part: None,
            column: None,
            line_end: None,
            seen: Vec::new(),
            asked: None,
            chapters_read: Vec::new(),
            spelling,
            library: Library::new(Settings::standard()),
            step: None,
            notation_library: NotationLibrary::new(Settings::standard()),
            refreshed: 0,
            runs: 0,
            numbers: Waiting::default(),
            patience: None,
        };
        open.seen = open.stamps();
        open.look_for_work_left();
        open.starts_here();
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

    /// The person who has it open: their name signs what they do.
    pub fn author(&self) -> &str {
        &self.author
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
        self.saving.is_modified(self.revision)
    }

    /// Runs an editing command. `before` is where the caret is: undoing puts it back.
    ///
    /// # Errors
    ///
    /// [`EditError`] when the command does not apply; the document is then unchanged.
    pub fn run(&mut self, command: Command, before: Option<Position>) -> Result<Done, EditError> {
        self.refuse_alone(&command)?;
        if let Command::SetLabel { label: Some(label), .. } = &command {
            self.check_name(label)?;
        }
        let typing = command.is_typing();
        // Typing continues the step before when it follows it at once and in place.
        let continues =
            typing && self.typing.as_ref().is_some_and(|last| last.caret == before && last.at.elapsed() < TYPING_PAUSE);
        let stamp = Stamp { author: self.author.clone(), date: crate::clock::now() };
        let taken = self.names_taken(&command);
        let mut editor = Editor::new(&mut self.document, stamp)
            .beside(taken.iter().map(String::as_str))
            .knowing(self.companions.acronyms());
        let change = editor.run(command)?;
        let before = self.selected_at(before);
        self.selection = followed(&self.selection, &change.undo);
        self.history.did(change.undo, before, continues);
        let done = self.changed(change.caret);
        // After `changed`, which ends a run of typing: this command starts or continues
        // one.
        self.typing = typing.then(|| Typing { caret: done.caret.clone(), at: Instant::now() });
        Ok(done)
    }

    /// The files of the folder a command must not give to a chapter: decker did not read them.
    fn names_taken(&self, command: &Command) -> Vec<String> {
        match command {
            Command::KeepInFiles { .. } => self.disk.names_taken(&self.folder, None),
            Command::RenameChapterFile { file, .. } => self.disk.names_taken(&self.folder, Some(file)),
            _ => Vec::new(),
        }
    }

    /// Undoes the last command, and selects again what was selected before it. `caret` is where
    /// the caret is now. `None` when there is nothing to undo.
    ///
    /// # Errors
    ///
    /// See [`History::undo`]; [`EditError::File`] when someone else changed a file the step would
    /// write.
    pub fn undo(&mut self, caret: Option<Position>) -> Result<Option<Done>, EditError> {
        self.may_step(true)?;
        let selected = self.selected_at(caret);
        let stepped = self.history.undo(&mut self.document, selected)?;
        self.stepped(stepped)
    }

    /// Does again the last command undone.
    ///
    /// # Errors
    ///
    /// As [`OpenDocument::undo`].
    pub fn redo(&mut self, caret: Option<Position>) -> Result<Option<Done>, EditError> {
        self.may_step(false)?;
        let selected = self.selected_at(caret);
        let stepped = self.history.redo(&mut self.document, selected)?;
        self.stepped(stepped)
    }

    /// What follows an undo or a redo that went well: a file it changed is written, and
    /// the document is noted as changed.
    fn stepped(&mut self, stepped: Option<Stepped>) -> Result<Option<Done>, EditError> {
        let Some(stepped) = stepped else { return Ok(None) };
        self.after_step(&stepped)?;
        if stepped.selection != Selection::Nothing {
            self.selection = stepped.selection;
        }
        self.mend_selection();
        Ok(Some(self.changed(self.selection.focus().cloned())))
    }

    /// What is selected, as the history keeps it, when a caller says the caret is at `caret`:
    /// the whole selection when it is the one the session knows, so that undoing a change of
    /// style selects the words again; the caret alone when a script named a place of its own.
    fn selected_at(&self, caret: Option<Position>) -> Selection {
        match caret {
            Some(caret) if self.selection.focus() != Some(&caret) => Selection::caret(caret),
            _ => self.selection.clone(),
        }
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

    /// Puts another document in the place of the open one. The undo history is about
    /// the old one and is dropped.
    fn replace(&mut self, document: Document) {
        self.document = document;
        self.forget_numbers();
        self.history = History::default();
        self.typing = None;
        self.revision += 1;
    }

    /// The document as the text of its file; that of the file of the chapter, when one is open
    /// alone.
    ///
    /// # Errors
    ///
    /// [`FolderError::Format`] when it cannot be written as text.
    pub fn text(&self) -> Result<String, FolderError> {
        let text = match self.names_of_files() {
            Some((file, main)) => decker_doc::format::write_chapter_alone(&self.document, file, &main),
            None => decker_doc::format::write(&self.document),
        };
        text.map_err(|source| FolderError::Format { path: self.folder.file().display().to_string(), source })
    }

    /// When each file was last written: the text, the notations, the bibliography
    /// files, the chapters.
    fn stamps(&self) -> Vec<Option<Written>> {
        let mut stamps = self.folder.stamps(&self.document.meta.bibliography);
        stamps.extend(self.disk.stamps(&self.folder));
        // Written by the window of the whole document, for the ones of its chapters.
        stamps.extend(self.alone.is_some().then(|| self.folder.seen(PLACES_FILE)));
        stamps
    }
}
