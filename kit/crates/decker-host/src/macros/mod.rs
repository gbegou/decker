//! Macros: Python scripts the person runs from inside decker Write or decker Stage.
//!
//! The design is in `docs/dev/python.md` (sections 3 and 7, and "Decided"). In short: the
//! window asks the host to run a macro (`Call::RunMacro`); the host starts the person's Python
//! on the file, with the address of a listener it opened for this run and a token in the
//! environment; the script's `decker.current()` connects and speaks the same messages as the
//! window, for this one session. What the script does is one step of undo, which is taken back
//! when it fails or is stopped. What the script prints reaches the window as pushes
//! ([`decker_session::MacroEvent`]).
//!
//! The files:
//!
//! | File | What it holds |
//! |---|---|
//! | `types.rs` | the values of the calls: the list, the interpreter, the question of consent |
//! | `find.rs` | listing the macros of a person and a document, their names, a new macro |
//! | `ask.rs` | a macro asks the person something, and waits |
//! | `python.rs` | which Python runs macros, the package that comes with the app |
//! | `pythons.rs` | every Python of the computer, for the list to choose from |
//! | `component.rs` | decker's own Python: getting it, updating it, removing it |
//! | `run.rs` | starting the interpreter, the listener the script talks to, ending the run |
//!
//! While a macro runs, the window may read the document but not change it: its calls that
//! edit are refused with a sentence ([`Host::macro_guard`]), since what the person typed would
//! be taken back with the macro if it failed. The macro's own connection is not refused.

mod ask;
mod component;
mod find;
pub(crate) mod python;
mod pythons;
mod run;
mod types;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};

use decker_session::{MacroEnd, Settings};

pub(crate) use find::{entry_of, read_text};
pub use run::random_word;
pub use types::{
    Interpreter, MacroCode, MacroConsent, MacroEntry, MacroExample, MacroList, MacroScope, PythonEntry, PythonKind,
    PythonList, PythonOffer,
};

use crate::extensions::{self, Beside, Extension};
use crate::host::{unknown, Host};
use crate::messages::{Call, Reply, SessionId};

/// Why there is no macros folder.
const NO_FOLDER: &str = "Could not find the macro folder: decker has no settings folder on this computer.";

/// A run that is going on, as the rest of the host sees it.
pub(crate) struct Run {
    /// The name of the macro, for the sentence that refuses the person's edits.
    name: String,
    /// Set when the person pressed Stop.
    stop: std::sync::atomic::AtomicBool,
    /// The last lines it printed, errors included.
    printed: Mutex<Vec<String>>,
    /// How the run ended, once it has, with what waits for that.
    ended: (Mutex<Option<MacroEnd>>, Condvar),
    /// Whether a person is there to answer what the macro asks: not when an assistant runs it.
    has_person: bool,
    /// What it asks now.
    asking: ask::Asking,
}

/// What the host keeps about macros.
pub(crate) struct Macros {
    /// Where the settings of the person are: the Python they chose, the documents they trust.
    settings: Mutex<Settings>,
    /// The Pythons known to run macros.
    pythons: python::Tried,
    /// The runs going on, one at most for each session.
    runs: Mutex<HashMap<SessionId, Arc<Run>>>,
}

impl Macros {
    /// The state of a new host: the settings of this computer's person, no run.
    pub(crate) fn new() -> Macros {
        Macros::with(Settings::standard())
    }

    /// The state with these settings. The shared places agreed to are known from the start.
    fn with(settings: Settings) -> Macros {
        settings.shared_places().iter().for_each(|place| decker_history::agree(place));
        Macros { settings: Mutex::new(settings), pythons: python::Tried::default(), runs: Mutex::new(HashMap::new()) }
    }

    /// The runs, locked for the caller. A lock left by a thread that panicked is taken all the
    /// same: the list is still good.
    fn runs(&self) -> MutexGuard<'_, HashMap<SessionId, Arc<Run>>> {
        self.runs.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The settings of the person.
    pub(crate) fn settings(&self) -> Settings {
        self.settings.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    /// The Python that runs the macros of a document, or why there is none.
    fn python_for(&self, place: &Place) -> python::Found {
        let document = python::ForDocument { key: &place.key, beside: place.folder_seen() };
        python::find(&self.settings(), &document, python::package_folder().as_deref(), &self.pythons)
    }
}

/// Where a session lives, as macros need it.
struct Place {
    /// The folder of the document or presentation: for a `.dkw` or `.dks` file, its working
    /// folder, where its `macros/` folder is.
    folder: PathBuf,
    /// What the consent to run the macros of the document is given to: the file for a file
    /// (the same path at every opening), the folder otherwise.
    key: PathBuf,
    /// Whether it is a presentation.
    presentation: bool,
}

impl Place {
    /// The folder the document is in as the person sees it: its own, or the one that holds its `.dkw` file.
    fn folder_seen(&self) -> &Path {
        if self.key == self.folder {
            return &self.folder;
        }
        self.key.parent().unwrap_or(&self.folder)
    }

    /// It, as what looks for extensions takes it.
    fn beside(&self) -> Beside<'_> {
        Beside { folder: &self.folder, key: &self.key, presentation: self.presentation }
    }

    /// The extensions there are for it.
    fn extensions(&self, settings: &Settings) -> Vec<Extension> {
        extensions::all(settings, Some(&self.beside()))
    }
}

impl Host {
    /// Keeps the person's settings somewhere else than the usual place: for tests.
    pub fn set_macro_settings(&self, settings: Settings) {
        *self.macros.settings.lock().unwrap_or_else(PoisonError::into_inner) = settings;
    }

    /// Answers a call about macros. A call of another kind is given back (`Err`), for the rest
    /// of the host to answer.
    pub(crate) fn macros_call(&self, call: Call) -> Result<Reply, Call> {
        let reply = match call {
            Call::MacroList { session } => self.macro_list(session),
            Call::MacroInterpreter { session } => self.macro_interpreter(session),
            Call::MacroPythons { session } => self.pythons(session),
            Call::GetPython { session } => self.get_python(session).map_or_else(Reply::Failed, Reply::Path),
            Call::StopPython => {
                Host::stop_python();
                Reply::Done
            }
            Call::RemovePython => self.remove_python().map_or_else(Reply::Failed, |()| Reply::Done),
            Call::SetMacroInterpreter { path, session, for_document } => {
                self.set_interpreter(path, session, for_document)
            }
            Call::RunMacro { session, path, consent, language } => {
                self.run_macro(session, &path, consent, language.as_deref())
            }
            Call::StopMacro { session } => {
                self.stop_macro(session);
                Reply::Done
            }
            Call::NewMacro { session, name, scope, from } => self.new_macro(session, &name, scope, from.as_deref()),
            Call::OpenMacroFolder { session, scope } => self.open_macro_folder(session, scope),
            Call::CopyMacro { session, path } => self.copy_macro(session, Path::new(&path)),
            Call::AnswerMacro { session, answers } => self.answer_macro(session, answers),
            // What a macro asks comes on its own connection (`run.rs`).
            Call::AskPerson { .. } => Reply::Failed("Only a macro that runs can ask the person.".to_string()),
            other => return Err(other),
        };
        Ok(reply)
    }

    /// What the person's consents about the document of a session are given to: its file, or its folder.
    pub(crate) fn consent_key(&self, session: SessionId) -> Option<PathBuf> {
        self.macro_place(session).map(|place| place.key)
    }

    /// The folder of a document or presentation session, and which it is.
    fn macro_place(&self, session: SessionId) -> Option<Place> {
        if let Some(folder) = self.ask_for(session, |open| open.folder().path().to_path_buf()) {
            return Some(Place {
                key: self.file_of(session).unwrap_or_else(|| folder.clone()),
                folder,
                presentation: false,
            });
        }
        let reply =
            self.ask_slides(session, Box::new(|open| Reply::Path(open.folder().path().to_string_lossy().into_owned())));
        match reply {
            Reply::Path(folder) => {
                let folder = PathBuf::from(folder);
                Some(Place { key: self.file_of(session).unwrap_or_else(|| folder.clone()), folder, presentation: true })
            }
            _ => None,
        }
    }

    /// The macros of a session's document, with what the window needs to show them.
    fn macro_list(&self, session: SessionId) -> Reply {
        let Some(place) = self.macro_place(session) else { return unknown(session) };
        let settings = self.macros.settings();
        let person = person_folder(&settings);
        let trusted = settings.macros_trusted(&place.key);
        let run = self.macros.runs().get(&session).cloned();
        let extensions = place.extensions(&settings);
        Reply::MacroList(Box::new(MacroList {
            macros: find::all(person.as_deref(), &place.folder, trusted, &extensions),
            extensions,
            person_folder: person.map(|folder| folder.to_string_lossy().into_owned()),
            document_folder: place.folder.join(find::FOLDER).to_string_lossy().into_owned(),
            python: settings.python().map(|path| path.to_string_lossy().into_owned()),
            examples: find::examples(),
            asking: run.as_ref().and_then(|run| run.asking.form()),
            running: run.map(|run| run.name.clone()),
        }))
    }

    /// Which Python would run a macro on this session's document, and whether it can.
    fn macro_interpreter(&self, session: SessionId) -> Reply {
        let Some(place) = self.macro_place(session) else { return unknown(session) };
        Reply::MacroInterpreter(self.macros.python_for(&place).report)
    }

    /// Every Python of this computer that macros could run on.
    fn pythons(&self, session: SessionId) -> Reply {
        let Some(place) = self.macro_place(session) else { return unknown(session) };
        let settings = self.macros.settings();
        let mut computer = pythons::Computer::here(place.folder_seen(), settings.folder());
        computer.named = pythons::of_the_launcher();
        Reply::MacroPythons(PythonList {
            pythons: computer.list(&self.macros.pythons),
            offer: component::offer(settings.folder()),
            removable: component::is_removable(settings.folder()),
        })
    }

    /// Sets the Python of macros, or clears it so that decker takes the first it finds: for the document of a session,
    /// or for all. The choice for all is also that of the document it is made in: one made before for that document
    /// alone would hide it.
    fn set_interpreter(&self, path: Option<String>, session: Option<SessionId>, for_document: bool) -> Reply {
        let path = path.map(|path| path.trim().to_string()).filter(|path| !path.is_empty());
        let settings = self.macros.settings();
        let set = || -> Result<(), String> {
            let package = python::package_folder();
            let path = path
                .map(|path| python::usable(Path::new(&path), &settings, package.as_deref(), &self.macros.pythons))
                .transpose()?;
            let place =
                session.map(|session| self.macro_place(session).ok_or("The document was closed.")).transpose()?;
            let own = path.as_deref().filter(|_| for_document);
            if let Some(place) = &place {
                settings.set_python_for(&place.key, own).map_err(|error| error.to_string())?;
            }
            if for_document && place.is_some() {
                return Ok(());
            }
            settings.set_python(path.as_deref()).map_err(|error| error.to_string())
        };
        set().map_or_else(Reply::Failed, |()| Reply::Done)
    }

    /// Makes a new macro and gives its path.
    fn new_macro(&self, session: SessionId, name: &str, scope: MacroScope, from: Option<&str>) -> Reply {
        let Some(place) = self.macro_place(session) else { return unknown(session) };
        let Some(folder) = self.macro_folder(&place, scope) else {
            return Reply::Failed(NO_FOLDER.to_string());
        };
        match find::make_new(&folder, name, place.presentation, from) {
            Ok(path) => Reply::Path(path.to_string_lossy().into_owned()),
            Err(why) => Reply::Failed(why),
        }
    }

    /// Copies a macro of an extension to the person's folder and gives its path.
    fn copy_macro(&self, session: SessionId, file: &Path) -> Reply {
        let Some(place) = self.macro_place(session) else { return unknown(session) };
        let Some(mine) = self.macro_folder(&place, MacroScope::Person) else {
            return Reply::Failed(NO_FOLDER.to_string());
        };
        match extensions::copy(&place.extensions(&self.macros.settings()), file, &mine) {
            Ok(path) => Reply::Path(path.to_string_lossy().into_owned()),
            Err(why) => Reply::Failed(why),
        }
    }

    /// Makes the macros folder of a scope if it is not there, and opens it in the file manager.
    fn open_macro_folder(&self, session: SessionId, scope: MacroScope) -> Reply {
        let Some(place) = self.macro_place(session) else { return unknown(session) };
        let Some(folder) = self.macro_folder(&place, scope) else {
            return Reply::Failed(NO_FOLDER.to_string());
        };
        if let Err(error) = std::fs::create_dir_all(&folder) {
            return Reply::Failed(decker_disk::refused(&folder, &error));
        }
        // Not being able to show the folder is no failure of the call: the path is the answer.
        let _ = crate::address::open_folder(&folder);
        Reply::Path(folder.to_string_lossy().into_owned())
    }

    /// The macros folder of a scope for a session.
    fn macro_folder(&self, place: &Place, scope: MacroScope) -> Option<PathBuf> {
        match scope {
            MacroScope::Document => Some(place.folder.join(find::FOLDER)),
            MacroScope::Person => person_folder(&self.macros.settings()),
            // Each has its own.
            MacroScope::Extension => None,
        }
    }

    /// Refuses a call of a window that would change a document while a macro runs on it.
    /// `None` when the call may go on: the session has no run, or the call only reads. Closing
    /// the session ends the run first (and puts the document back).
    pub(crate) fn macro_guard(&self, call: &Call) -> Option<Reply> {
        if self.macros.runs().is_empty() {
            return None;
        }
        if let Call::Close { session } = call {
            self.stop_macro(*session);
            self.wait_for_macro(*session);
            return None;
        }
        let session = edited_session(call)?;
        let is_save = matches!(call, Call::Save { .. } | Call::SaveAs { .. });
        // Saving waits with the macro: what it did so far may be taken back.
        let asking = self.macros.runs().get(&session).filter(|run| is_save && run.asking.form().is_some()).cloned();
        if let Some(run) = asking {
            return Some(Reply::Failed(format!(
                "Saving waits until the macro \"{}\" has your answer. Answer it in the Macros panel, or cancel it there.",
                run.name
            )));
        }
        self.kept_by_macro(session).map(Reply::Failed)
    }

    /// Why a session cannot be edited now: a macro runs on it. `None` when none does.
    pub fn kept_by_macro(&self, session: SessionId) -> Option<String> {
        let run = self.macros.runs().get(&session).cloned()?;
        Some(format!("The macro \"{}\" is running. Wait until it ends, or stop it in the Macros menu.", run.name))
    }
}

/// The macros folder of the person, inside decker's settings folder.
fn person_folder(settings: &Settings) -> Option<PathBuf> {
    settings.folder().map(|folder| folder.join(find::FOLDER))
}

/// The session a call changes, when it is a call that changes a document or a presentation;
/// `None` for the calls that only read.
fn edited_session(call: &Call) -> Option<SessionId> {
    match call {
        Call::Input { session, .. }
        | Call::Run { session, .. }
        | Call::SetSource { session, .. }
        | Call::Reload { session }
        | Call::ReloadChapters { session }
        | Call::Recover { session, .. }
        | Call::Save { session }
        | Call::SaveAs { session, .. }
        | Call::SaveVersion { session, .. }
        | Call::RestoreVersion { session, .. }
        | Call::Receive { session, .. }
        | Call::MergeWord { session, .. }
        | Call::Choose { session, .. }
        | Call::ReplaceWord { session, .. }
        | Call::ChangeBibEntries { session, .. }
        | Call::ChangeNotations { session, .. }
        | Call::PasteHtml { session, .. }
        | Call::AddPicture { session, .. }
        | Call::AddPictureData { session, .. }
        | Call::AddComputerFont { session, .. }
        | Call::AddDrawing { session }
        | Call::SetAuthor { session, .. }
        | Call::SlidesRun { session, .. }
        | Call::SlidesSelect { session, .. }
        | Call::SlidesInput { session, .. }
        | Call::SlidesUndo { session }
        | Call::SlidesRedo { session }
        | Call::BeginStep { session, .. }
        | Call::EndStep { session, .. }
        | Call::InsertMarkdown { session, .. }
        | Call::InsertBlocks { session, .. }
        | Call::BringQuestions { session, .. }
        | Call::BringDocument { session, .. }
        | Call::ChangeValues { session, .. }
        | Call::PutPicture { session, .. } => Some(*session),
        Call::Batch { calls } => calls.iter().find_map(edited_session),
        _ => None,
    }
}
