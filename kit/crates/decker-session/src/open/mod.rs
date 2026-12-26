//! An open document: everything the session keeps about one, and what can be asked of
//! it.
//!
//! [`OpenDocument`] is the session without its thread: plain calls, one after the
//! other. All the logic is here so that it can be tested, and read, without thinking
//! about threads; `worker.rs` only carries messages to it.
//!
//! The document has a **revision number** that goes up by one with every change. What
//! is sent to a window carries the revision it shows ([`Delta::revision`]), so that a
//! window never draws something older over something newer. Typesetting is in `pages.rs`.

use serde::{Deserialize, Serialize};
use std::path::Path;
use std::time::{Duration, Instant};
use ts_rs::TS;

use decker_container::KeptWork;
use decker_doc::edit::{Command, EditError, Editor, Stamp};
use decker_doc::{Document, Position};
use decker_typeset::{Compiled, Engine, Geometry, Moment, PdfError, PdfRequest};

use crate::chapter_at::ChapterAt;
use crate::companions::{read_template, Companions};
use crate::folder::{Folder, FolderError, Written};
use crate::history::{History, Stepped};
use crate::library::Library;
use crate::notation_library::NotationLibrary;
use crate::on_disk::OnDisk;
use crate::pdf_choices::PdfChoices;
use crate::places::PLACES_FILE;
use crate::saving::Saving;
use crate::settings::Settings;
use crate::spelling_document::Spelling;
use crate::view::View;
use numbers::Waiting;

mod alone;
mod apply;
mod assistant;
mod bibliography;
mod changes;
mod chapters;
mod found;
mod input;
mod label_marks;
mod labels;
mod left_at;
mod library;
mod notations;
mod numbers;
mod outside;
mod pages;
mod script;
mod source;
mod spell;
mod stretch;

pub(crate) use apply::{apply, Applied, Context as BibContext};
pub use bibliography::{BibChange, BibEntriesChanged, BibliographyError};
pub use changes::FoundChange;
pub use input::{Copied, Input, Key, Selection, Shown, TitlePart};
pub use label_marks::LabelMark;
pub use labels::LabelHints;
pub use left_at::{FoundAgain, LeftAt};
pub(crate) use notations::{apply as apply_notations, Applied as AppliedNotations, Context as NotationContext};
pub use notations::{NotationsChanged, NotationsError};
pub use pages::{Delta, EchoDelta};
pub use source::SourceError;
pub use spell::Squiggle;

/// Typing goes on as one step of undo until the person stops for this long.
pub(crate) const TYPING_PAUSE: Duration = Duration::from_secs(2);

/// The pages a chapter kept in a file is on, counted from 0. `name` is one a person gives it, as
/// [`Document::chapter_file_named`] takes them.
fn pages_of_chapter(document: &Document, geometry: &Geometry, name: &str) -> Result<Vec<usize>, String> {
    let file = document.chapter_file_named(name);
    let found = document.chapter_files().into_iter().find(|one| !one.unread && Some(one.file) == file);
    let found = found.ok_or_else(|| format!("{name} is not a chapter of this document."))?;
    let spots = document.blocks()[found.blocks].iter().filter_map(|block| geometry.block(block.id));
    let pages: Vec<usize> = spots.flat_map(|spot| spot.boxes.iter().map(|spot| spot.page)).collect();
    match (pages.iter().min(), pages.iter().max()) {
        (Some(first), Some(last)) => Ok((*first..=*last).collect()),
        _ => Err(format!("The chapter in {name} is on no page.")),
    }
}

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
    /// The part of the title block that was clicked last, until something else is done.
    title_part: Option<TitlePart>,
    /// How far from the left of the page the up and down arrows aim, while they are
    /// being pressed.
    column: Option<f64>,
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
}

impl OpenDocument {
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
            title_part: None,
            column: None,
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
        let mut editor = Editor::new(&mut self.document, stamp).beside(taken.iter().map(String::as_str));
        let change = editor.run(command)?;
        let before = self.selected_at(before);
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

    /// The document as PDF, from the pages as last typeset (so call
    /// [`OpenDocument::refresh`] first), as the document says and `choices` changes.
    /// `None` when there are no pages: nothing was typeset yet, or Typst refused the
    /// document.
    ///
    /// Pages typeset a chapter at a time give the same file. Only when a link in them leads
    /// nowhere is the document typeset again as one, which takes some seconds when it is long.
    ///
    /// Nor are the pages those shown when the authors are hidden for this file only.
    pub fn pdf(&self, engine: &Engine, choices: &PdfChoices) -> Option<Result<Vec<u8>, String>> {
        let (compiled, shown) = (self.view.compiled()?, self.view.document()?);
        let changed = choices.applied_to(&self.document.meta);
        let same_pages = changed.as_ref().is_none_or(|meta| meta.hide_authors == self.document.meta.hide_authors);
        let metadata = changed.as_ref().unwrap_or(&self.document.meta).written();
        let standard = choices.standard.clone().unwrap_or_else(|| self.document.layout.output.pdf_standard.clone());
        let write = |compiled: &Compiled, geometry: Option<&Geometry>| {
            let pages = match (&choices.chapter, geometry) {
                (Some(file), Some(geometry)) => Some(pages_of_chapter(&self.document, geometry, file)?),
                _ => choices.ranks(compiled.page_count())?,
            };
            let (pages, metadata, now) = (pages.as_deref(), Some(&metadata), Moment::now());
            let asked = PdfRequest { standard: &standard, tagged: choices.tagged, pages, metadata, now };
            Ok(compiled.pdf_as(&asked))
        };
        // Numbers that wait are not exported.
        if same_pages && !self.view.has_waiting_numbers() {
            match write(compiled, self.view.geometry()) {
                Ok(Err(PdfError::Unlinked)) => {}
                done => return Some(done.and_then(|pdf| pdf.map_err(|error| error.to_string()))),
            }
        }
        let mut document = shown.clone();
        let files = self.companions.files(&self.folder);
        let mut options = self.companions.options(&self.document.meta.language);
        options.template = read_template(&self.folder, &self.document.layout.output.typst_template);
        options.alone = self.alone_for_pages();
        document.meta = changed.unwrap_or(document.meta);
        let whole = decker_typeset::typeset(engine, &document, &files, &options).ok()?;
        let geometry = Geometry::read(&whole.compiled, &whole.written);
        Some(write(&whole.compiled, Some(&geometry)).and_then(|pdf| pdf.map_err(|error| error.to_string())))
    }

    /// On how many pages the chapter kept in `file` is, as last typeset.
    ///
    /// # Errors
    ///
    /// A sentence, when it is not a chapter of the document or is on no page.
    pub fn pages_of_chapter(&self, file: &str) -> Result<usize, String> {
        let geometry = self.view.geometry().ok_or("The document has no pages.")?;
        Ok(pages_of_chapter(&self.document, geometry, file)?.len())
    }

    /// The words a PDF would give to a displayed formula of this document; `None` for one that
    /// Typst refuses.
    pub fn say_formula(&self, engine: &Engine, source: &str) -> Option<String> {
        self.companions.say_formula(engine, &self.folder, &self.document.meta.language, source)
    }

    /// Saves the document in its files. Gives the files of chapters that are no more and that stay
    /// in the folder, because someone else changed them: the person is told.
    ///
    /// # Errors
    ///
    /// [`FolderError::Changed`] when someone else wrote a file since it was read or written here,
    /// another [`FolderError`] when one cannot be written; the document stays modified.
    pub fn save(&mut self) -> Result<Vec<String>, FolderError> {
        self.save_it(false)
    }

    /// Saves the document even over what someone else wrote: the person was asked.
    ///
    /// # Errors
    ///
    /// [`FolderError`] when the file cannot be written; the document stays modified.
    pub fn save_over(&mut self) -> Result<Vec<String>, FolderError> {
        self.save_it(true)
    }

    /// Does the work of [`OpenDocument::save`] and [`OpenDocument::save_over`].
    fn save_it(&mut self, over: bool) -> Result<Vec<String>, FolderError> {
        if !over {
            self.take_quiet();
        }
        let (disk, folder, document) = (&mut self.disk, &self.folder, &self.document);
        let saved = self.saving.save(self.revision, |copies| disk.save(folder, document, over, copies));
        // Also when it stopped half way: what was written is not someone else's. What someone
        // else wrote in a chapter with no work here was left alone: it is read at the next look.
        if self.disk.changed(&self.folder).is_empty() {
            self.mark_seen(true);
        } else if saved.is_ok() {
            self.mark_seen(false);
        }
        saved
    }

    /// Writes the recovery copy, if the document changed since the last one. Meant to
    /// be called now and then.
    ///
    /// # Errors
    ///
    /// [`FolderError`] when the copy cannot be written.
    pub fn keep_recovery(&mut self) -> Result<(), FolderError> {
        if self.saving.wants_copy(self.revision) {
            self.saving.keep(self.revision, &self.text()?)?;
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
        if let Some(file) = self.chapter_alone().map(str::to_string) {
            return self.use_recovery_alone(&file, text);
        }
        let recovered = self.folder.parse(text, &self.companions.acronyms())?;
        self.replace(recovered);
        self.disk.adopt(&self.folder, &self.document);
        let written = self.disk.written_already(&self.folder, &self.document);
        let changed = self.saving.taken(self.revision, text, |name| written.contains(name))?;
        self.others_changed(&changed);
        self.look_for_work_left();
        Ok(())
    }

    /// Drops the recovery copy: the person chose the saved file.
    pub fn forget_recovery(&mut self) {
        self.saving.dropped();
    }

    /// Notes that a copy of the state `revision` was made elsewhere and is the document from now
    /// on ("Save as"): this file stays as it was last saved.
    pub fn kept_elsewhere(&mut self, revision: u64) {
        self.saving.kept_elsewhere(revision);
    }

    /// Goes on in the copy at `path`, just made of the state `revision` ("Save as"): the text, what
    /// can be undone and what is selected stay as they are, and what was typed since the copy was
    /// made is unsaved there. The files beside the text are read again, from the copy.
    pub fn goes_on(&mut self, path: &Path, revision: u64) {
        let folder = Folder::at(path);
        self.saving.goes_on(&folder, revision);
        self.folder = folder;
        self.disk = self.of_copy().unwrap_or_default();
        self.companions.read_notations(&self.folder);
        self.companions.read_bibliography(&self.folder, &self.document.meta.bibliography);
        self.files_changed();
        self.spelling.goes_on(self.folder.path());
        self.mark_seen(true);
    }

    /// What the files of the copy the document goes on in hold.
    fn of_copy(&self) -> Result<OnDisk, FolderError> {
        let (text, mut disk) = OnDisk::read(&self.folder)?;
        let document = self.folder.parse(&text, &self.companions.acronyms())?;
        disk.says(&self.folder, &document, true, None);
        Ok(disk)
    }

    /// Has a function called now and then, before the folder is looked at, with whether there is
    /// unsaved work: the host uses it to bring the folder up to date with a `.dkw` file.
    pub fn watch(&mut self, watch: impl FnMut(bool) + Send + 'static) {
        self.saving.set_watch(watch);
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
