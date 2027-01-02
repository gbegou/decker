//! An open presentation: the session of decker Stage.
//!
//! It is built as the session of a document is, and shares with it all that is not
//! about documents:
//!
//! | Shared with documents | Its own |
//! |---|---|
//! | the folder: saving without half a file, the recovery copy, pictures taken in (`folder.rs`) | the file is `presentation.toml`, read and written by [`decker_slides::format`] |
//! | the notations and the bibliography (`companions.rs`) | a whole [`Selection`] (slides, elements, or text) where a document has a caret |
//! | the clock that signs changes, the pause that ends a run of typing | undo and redo of the presentation's transactions (`history.rs`) |
//! | the watch on changes made outside decker ([`Outside`]) | pages reported by slide, not by rank, and elements Typst refused kept aside (`view.rs`) |
//! | the thread and its loop: requests, coalesced typesetting, recovery now and then | the values sent to a window: [`SlideDelta`], [`SlideShown`] (`shown.rs`) |
//! | the typesetter ([`decker_typeset::Engine`]) and the [`Event`](crate::Event)s it is pushed with | presenting a slide at a click, a PDF of slides or of clicks |
//!
//! Like the document's, it is read in two halves: [`OpenPresentation`] (this file and
//! `edit.rs`) is the logic as plain calls, tested without a thread;
//! [`SlideSession`] (`worker.rs`) is the thread that makes them.
//!
//! A window of slides sends editing commands ([`decker_slides::edit::Command`]) and
//! selections as they are: what a click on the canvas selects is found from the frames
//! the session sends ([`SlideShown::frames`], [`decker_typeset::slides::hit`]). Inside
//! the text of an element it sends keys and clicks ([`SlideInput`], `typing.rs`), as the
//! pages of a document do, and the session moves the caret from where the letters are
//! on the page ([`SlideShown::text`]).
//!
//! A drawing of a document is a presentation of one slide in a folder of the document,
//! edited by a session of this kind (`drawing.rs`).

mod assistant;
mod called;
mod carry;
mod compare;
mod create;
mod drawing;
mod edit;
mod editions;
mod fields;
mod found;
mod history;
mod library_pictures;
mod notations;
mod outputs;
mod presenting;
mod reuse;
mod samples;
mod script;
mod shown;
mod spell;
mod starter;
mod typing;
mod unread;
mod unseen;
mod view;
mod whole;
mod worker;

use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use decker_container::KeptWork;
use decker_slides::edit::{Position, Selection};
use decker_slides::{format, Container, Presentation};
use decker_text::CharStyle;
use decker_typeset::{Files, Patience};

use crate::companions::Companions;
use crate::folder::{Folder, FolderError, Written};
use crate::history::OpenStep;
use crate::library::Library;
use crate::notation_library::NotationLibrary;
use crate::open::Outside;
use crate::saving::Saving;
use crate::settings::Settings;

pub use carry::Carried;
pub(crate) use carry::{defined, inside, is_name, take_in};
pub use compare::{compare, ComparedSlide, SlideDifference, SlidesAt, SlidesCompared};
pub use create::{create_presentation, create_presentation_with};
pub use drawing::{create_drawing, drawing_folder};
pub use edit::SlideSourceError;
pub use fields::FieldsOf;
pub use history::{SlideHistory, SlideStepped};
pub use outputs::{MadePdf, PictureFormat};
pub use presenting::{
    Cover, Ink, InkChange, InkEdit, InkPlace, InkPoint, InkStroke, InkTool, PlaceInk, Pointer, Presenting, Showing,
};
pub use reuse::{create_with_layouts, OverviewSlide, ReuseError, SlidesOverview};
pub use samples::{LayoutPicture, LayoutSamples};
pub use shown::{ElementFrame, LayerPicture, SlideDelta, SlideLayer, SlideLayers, SlidePage, SlideShown, TextShown};
pub use spell::{MisspeltSlide, SlideMisspellings, SlideMisspelt, SlideSpelling, SlideSquiggle};
pub use typing::SlideInput;
pub use worker::{SlideRequest, SlideSession};

use view::SlideView;

/// The last typing command: what the next one may continue.
#[derive(Debug)]
struct Typing {
    /// What it left selected (the caret after the letters).
    selection: Selection,
    /// When it was made.
    at: Instant,
}

/// A presentation that is open: its content, its files, its history, its pages, what
/// is selected.
#[derive(Debug)]
pub struct OpenPresentation {
    /// Where it lives.
    folder: Folder,
    /// The presentation.
    presentation: Presentation,
    /// Its notations and bibliography.
    companions: Companions,
    /// What can be undone and redone.
    history: SlideHistory,
    /// Its pages.
    view: SlideView,
    /// Who edits: signs what is signed.
    author: String,
    /// The number of the present state: up by one with every change.
    revision: u64,
    /// How many times something besides the text may have changed what is typeset: see
    /// [`OpenPresentation::files_changed`].
    refreshed: u64,
    /// What of it is on the disk.
    saving: Saving,
    /// The last command, when it was typing.
    typing: Option<Typing>,
    /// What is selected.
    selection: Selection,
    /// The edition that is presented; `None` for the talk.
    presented: Option<String>,
    /// When each file was last written, as last seen (see [`Folder::stamps`]).
    seen: Vec<Option<Written>>,
    /// The version of its file that was last read or written here; `None` for one of someone else.
    /// Another one is not written over without asking, also when it could not be read.
    file: Option<Written>,
    /// Where the up and down arrows aim, across the page, while they are pressed one
    /// after the other (see `typing/keys.rs`).
    column: Option<f64>,
    /// The place the End key went to when it is also where the next line starts (a word is cut there): the caret
    /// is drawn at the end of its line.
    line_end: Option<Position>,
    /// The style set at a bare caret (bold, then type), with the caret it was set at:
    /// the next letters typed there take it. Forgotten once the selection moves.
    caret_style: Option<(Selection, CharStyle)>,
    /// The step a script has open (see `script.rs`).
    step: Option<OpenStep>,
    /// The person's library of entries, read when an entry is first looked for.
    library: Library,
    /// The person's library of notations, likewise.
    notation_library: NotationLibrary,
    /// The spell checking: what was found in each text, and what the window was told.
    spelling: SlideSpelling,
    /// How long its own Typst code is waited for, when somebody can be asked.
    patience: Option<Arc<Patience>>,
}

impl OpenPresentation {
    /// Opens the presentation at a path (its folder, or its `presentation.toml`).
    /// `author` signs what is signed. The first slide is shown, nothing on it selected.
    ///
    /// Also gives the text of a recovery copy, when the last run left one: the caller
    /// asks the person, then calls [`OpenPresentation::use_recovery`] or
    /// [`OpenPresentation::forget_recovery`].
    ///
    /// # Errors
    ///
    /// [`FolderError`] when the file cannot be read or is not a presentation.
    pub fn open(path: &Path, author: &str) -> Result<(OpenPresentation, Option<String>), FolderError> {
        OpenPresentation::open_keeping(path, author, None)
    }

    /// As [`OpenPresentation::open`], with the place where this computer keeps unsaved work: the recovery
    /// copies are there, and not beside the presentation, where a co-author or another computer would
    /// find them. The apps open so.
    ///
    /// # Errors
    ///
    /// The same as [`OpenPresentation::open`].
    pub fn open_keeping(
        path: &Path,
        author: &str,
        place: Option<KeptWork>,
    ) -> Result<(OpenPresentation, Option<String>), FolderError> {
        let folder = Folder::of_presentation(path);
        // The version first: what is written from then on is someone else's.
        let file = folder.changed();
        let (presentation, companions) = read(&folder)?;
        let saved = folder.read_text().unwrap_or_default();
        let (saving, recovery) = Saving::opened(&folder, place, |copy| copy == saved);
        let folder_path = folder.path().to_path_buf();
        let mut open = OpenPresentation {
            selection: first_slide(&presentation),
            folder,
            presentation,
            companions,
            history: SlideHistory::default(),
            view: SlideView::default(),
            author: author.to_string(),
            revision: 0,
            refreshed: 0,
            saving,
            typing: None,
            seen: Vec::new(),
            file: None,
            presented: None,
            column: None,
            line_end: None,
            caret_style: None,
            step: None,
            library: Library::new(Settings::standard()),
            notation_library: NotationLibrary::new(Settings::standard()),
            spelling: SlideSpelling::new(folder_path.as_path()),
            patience: None,
        };
        open.see(file);
        Ok((open, recovery))
    }

    /// The presentation.
    pub fn presentation(&self) -> &Presentation {
        &self.presentation
    }

    /// Its notations and bibliography.
    pub fn companions(&self) -> &Companions {
        &self.companions
    }

    /// Where it lives.
    pub fn folder(&self) -> &Folder {
        &self.folder
    }

    /// The number of its present state.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// What is selected.
    pub fn selection(&self) -> &Selection {
        &self.selection
    }

    /// Whether it has changes that are not saved.
    pub fn is_modified(&self) -> bool {
        self.saving.is_modified(self.revision)
    }

    /// Changes the name that signs what is signed from now on.
    pub fn set_author(&mut self, author: &str) {
        self.author = author.to_string();
    }

    /// The file, when someone else wrote it since it was read or written here. A file that is gone
    /// is no version of someone else's: saving makes it again.
    pub fn changed_outside(&self) -> Option<String> {
        let now = self.folder.changed();
        let changed = now.is_some() && now != self.file;
        changed.then(|| self.folder.file().display().to_string())
    }

    /// Saves the presentation.
    ///
    /// # Errors
    ///
    /// [`FolderError::Changed`] when someone else wrote the file since it was read or written here,
    /// another [`FolderError`] when it cannot be written; the presentation stays modified.
    pub fn save(&mut self) -> Result<(), FolderError> {
        self.save_it(false)
    }

    /// Saves the presentation even over what someone else wrote: the person was asked.
    ///
    /// # Errors
    ///
    /// [`FolderError`] when the file cannot be written; the presentation stays modified.
    pub fn save_over(&mut self) -> Result<(), FolderError> {
        self.save_it(true)
    }

    /// Does the work of [`OpenPresentation::save`] and [`OpenPresentation::save_over`].
    fn save_it(&mut self, over: bool) -> Result<(), FolderError> {
        let text = self.text()?;
        if let Some(path) = self.changed_outside().filter(|_| !over) {
            return Err(FolderError::Changed { path });
        }
        self.saving.save(self.revision, |_| self.folder.save_text(&text))?;
        // The file says now what is used.
        self.presentation.put_right.clear();
        // What someone else wrote just after is not ours.
        self.see(self.folder.changed().filter(|version| version.is_of(text.as_bytes())));
        Ok(())
    }

    /// Writes the recovery copy, if the presentation changed since the last one. Meant to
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

    /// Takes the text of a recovery copy as the presentation: the work the last run did not
    /// save. The presentation is then modified, and the copy stays until it is saved.
    ///
    /// # Errors
    ///
    /// [`FolderError::Slides`] when the copy cannot be read; the presentation is unchanged.
    pub fn use_recovery(&mut self, text: &str) -> Result<(), FolderError> {
        let recovered = parse(&self.folder, text, &self.companions)?;
        self.replace(recovered);
        if !self.saving.taken(self.revision, text, |_| false)?.is_empty() {
            // Someone else's version since: the next look asks, and until then nothing is saved.
            self.seen = vec![None];
            self.file = None;
        }
        Ok(())
    }

    /// Drops the recovery copy: the person chose the saved file.
    pub fn forget_recovery(&mut self) {
        self.saving.dropped();
    }

    /// Notes that a copy of the state `revision` was made elsewhere and is the presentation from now
    /// on ("Save as"): this file stays as it was last saved.
    pub fn kept_elsewhere(&mut self, revision: u64) {
        self.saving.kept_elsewhere(revision);
    }

    /// Goes on in the copy at `path`, just made of the state `revision` ("Save as"): the slides, what
    /// can be undone and what is selected stay as they are, and what was typed since the copy was
    /// made is unsaved there. The files beside the text are read again, from the copy.
    pub fn goes_on(&mut self, path: &Path, revision: u64) {
        let folder = Folder::of_presentation(path);
        self.saving.goes_on(&folder, revision);
        self.folder = folder;
        self.companions.read_notations(&self.folder);
        self.companions.read_bibliography(&self.folder, &self.presentation.meta.bibliography);
        self.files_changed();
        self.spelling.goes_on(self.folder.path());
        self.see(self.folder.changed());
    }

    /// Has a function called now and then, before the folder is looked at, with whether there is
    /// unsaved work: the host uses it to bring the folder up to date with a `.dks` file.
    pub fn watch(&mut self, watch: impl FnMut(bool) + Send + 'static) {
        self.saving.set_watch(watch);
    }

    /// Notes the files as they are, `file` being the version of the presentation's own: what is done
    /// from now on starts from them.
    fn see(&mut self, file: Option<Written>) {
        self.file = file;
        self.seen = self.stamps();
        self.saving.starts_from(&[]);
    }

    /// Notes whether a field of a window (the speaker notes, the source) holds something typed that it
    /// sends after a pause: until then, the files are not read again.
    pub fn held_in_window(&mut self, holds: bool) {
        self.saving.held_in_window(holds);
    }

    /// Looks whether the files changed outside decker, and reads again what can be
    /// read without losing work. Meant to be called now and then. As a document's (see
    /// [`crate::OpenDocument::look_outside`]).
    pub fn look_outside(&mut self) -> Outside {
        if self.saving.is_look_put_off() {
            return Outside::Nothing;
        }
        self.saving.before_look(self.revision);
        if !self.folder.path().exists() {
            // Renamed or moved away while it is open: what was read is still good.
            return Outside::Nothing;
        }
        let now = self.stamps();
        if now == self.seen {
            return self.look_at_pictures();
        }
        // The first stamp is that of the file; the others are the companions'.
        let written = now.first().copied().flatten();
        let file_changed = written.is_some() && written != self.file;
        if file_changed && self.is_modified() {
            return if self.saving.is_news(vec![(String::new(), written)]) {
                Outside::Conflict
            } else {
                self.look_at_pictures()
            };
        }
        if file_changed && self.reload().is_ok() {
            return Outside::Reloaded;
        }
        self.companions.read_notations(&self.folder);
        self.companions.read_bibliography(&self.folder, &self.presentation.meta.bibliography);
        // An element Typst refused may have needed what changed.
        self.view.forget_failed();
        self.seen = now;
        Outside::Companions
    }

    /// Looks whether a picture on the slides was replaced, as a document does. An element Typst refused
    /// may have been refused for its picture.
    fn look_at_pictures(&mut self) -> Outside {
        if !self.companions.pictures_changed() {
            return Outside::Nothing;
        }
        self.view.forget_failed();
        Outside::Companions
    }

    /// Reads the presentation and its companions again from the files, dropping
    /// unsaved changes and the undo history.
    ///
    /// # Errors
    ///
    /// [`FolderError`] when the file cannot be read; the open presentation is
    /// unchanged.
    pub fn reload(&mut self) -> Result<(), FolderError> {
        let file = self.folder.changed();
        let (presentation, companions) = read(&self.folder)?;
        self.companions = companions;
        self.spelling.read_lists();
        self.replace(presentation);
        self.view.forget_failed();
        self.saving.was_read(self.revision);
        self.see(file);
        Ok(())
    }

    /// Forgets which pages were reported: the next refresh sends them all.
    pub fn forget_reported(&mut self) {
        self.view.forget_reported();
        self.spelling.resend();
    }

    /// Puts another presentation in the place of the open one. The undo history is
    /// about the old one and is dropped; so is the selection, whose ids mean nothing
    /// in the new one (ids are given anew when a file is read).
    fn replace(&mut self, presentation: Presentation) {
        self.selection = first_slide(&presentation);
        self.presentation = presentation;
        self.history = SlideHistory::default();
        self.typing = None;
        self.revision += 1;
    }

    /// The presentation as the text of its file.
    ///
    /// # Errors
    ///
    /// [`FolderError::Slides`] when it cannot be written as text.
    pub fn text(&self) -> Result<String, FolderError> {
        format::write(&self.presentation)
            .map_err(|source| FolderError::Slides { path: self.folder.file().display().to_string(), source })
    }

    /// The files Typst may read, and what it is told of the companions.
    fn typesetting(&self) -> (Files, decker_typeset::slides::Options) {
        let texts = self.companions.options(&self.presentation.meta.language);
        let mut files = self.companions.files(&self.folder);
        if let Some(patience) = &self.patience {
            files = files.waited_for_by(Arc::clone(patience));
        }
        (files, decker_typeset::slides::Options { texts, in_editor: true, ..Default::default() })
    }

    /// Says who is asked when the presentation's own Typst code takes long.
    pub(crate) fn waited_for_by(&mut self, patience: Arc<Patience>) {
        self.patience = Some(patience);
    }

    /// When each file was last written: the presentation, the notations, the
    /// bibliography files.
    fn stamps(&self) -> Vec<Option<Written>> {
        self.folder.stamps(&self.presentation.meta.bibliography)
    }
}

/// Reads the presentation of a folder and its companions: the notations first, whose
/// acronyms are needed to read the texts, then the bibliography it names.
fn read(folder: &Folder) -> Result<(Presentation, Companions), FolderError> {
    let mut companions = Companions::of(folder);
    let presentation = parse(folder, &folder.read_text()?, &companions)?;
    companions.read_bibliography(folder, &presentation.meta.bibliography);
    Ok((presentation, companions))
}

/// Reads a presentation from a text of its file.
fn parse(folder: &Folder, text: &str, companions: &Companions) -> Result<Presentation, FolderError> {
    format::read(text, &companions.acronyms())
        .map_err(|source| FolderError::Slides { path: folder.file().display().to_string(), source })
}

/// The first slide shown with nothing on it selected; nothing when there is no slide.
fn first_slide(presentation: &Presentation) -> Selection {
    presentation.slides().first().map_or(Selection::Nothing, |slide| Selection::on(Container::Slide(slide.id)))
}
