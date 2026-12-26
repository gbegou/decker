//! The answers to the calls of the window of a library ([`ManagerCall`]).
//!
//! `Host::manager_answer` is the list: one line for each call, which does it or names the function
//! below that does. `look_up` is the one road from a window to the network: it asks doi.org for a
//! record, for a command of the person, once they allowed it.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use decker_papers::identifier;
use decker_papers::lookup::{self, Registry};
use decker_science::bib::{key_by, BibEntry, BibSource, KeyRule, KEY_PARTS, KEY_PATTERNS};
use decker_science::csl::STYLES;
use decker_session::{Added, BibEntryEdit, ExportForm, LibraryKind, OnClash, OpenLibrary};

use super::errands::{Done, Errand, Gift, Shown};
use super::messages::{ManagerCall, ManagerOptions, ManagerReply};
use super::{locked, Shared};
use crate::host::{unknown, Host};
use crate::messages::{Call, Reply, SessionId};

/// The variable of the tests, which names a registry on this computer (`decker-papers`).
const REGISTRY: &str = "DECKER_DOI_REGISTRY";

/// The folder beside a library for the PDF files that come without a place of their own.
const PAPERS: &str = "papers";

/// A reply of a library's window.
fn said(reply: ManagerReply) -> Reply {
    Reply::Manager(Box::new(reply))
}

/// `Done`, or the sentence that says why not.
fn done(result: Result<(), String>) -> Reply {
    result.map_or_else(Reply::Failed, |()| Reply::Done)
}

/// The registry of the DOIs.
fn registry() -> &'static Registry {
    static REGISTRY_USED: OnceLock<Registry> = OnceLock::new();
    REGISTRY_USED.get_or_init(|| {
        let local = std::env::var(REGISTRY).ok().and_then(|address| Registry::on_this_computer(&address));
        local.unwrap_or_else(Registry::standard)
    })
}

/// A record of the registry as an entry.
fn record(text: &str) -> Result<BibEntryEdit, String> {
    let mut source = BibSource::default();
    source
        .import(text, &KeyRule::default())
        .map_err(|error| format!("doi.org did not send a valid record: {error}. Try again later."))?;
    let entry = source.entries().next().ok_or("No record found for this identifier.")?;
    Ok(BibEntryEdit::of(entry))
}

/// The patterns offered ready made, each with the key it gives a paper many have read.
fn patterns_shown() -> Vec<(String, String)> {
    let mut paper = BibEntry::default();
    paper.set("author", "Roe, P. L.");
    paper.set("title", "Approximate Riemann solvers, parameter vectors, and difference schemes");
    paper.set("year", "1981");
    KEY_PATTERNS.iter().map(|pattern| ((*pattern).to_string(), key_by(pattern, &paper))).collect()
}

/// What was put in a library, for its window.
fn told(added: Option<Added>) -> Reply {
    let taken = added.as_ref().and_then(|one| one.taken.clone());
    said(ManagerReply::Taken { key: added.map(|one| one.key), taken })
}

/// What a document did with entries it was given, or with keys that changed.
fn used(place: &Path, done: Done) -> Reply {
    match done {
        Done::Given { clashes, renamed } => said(ManagerReply::Used { clashes, renamed }),
        Done::Failed(why) => Reply::Failed(why),
        _ => Reply::Failed(format!("{} is no longer open.", place.display())),
    }
}

impl Host {
    /// Answers a call of the window of a library.
    pub(super) fn manager_answer(&self, call: ManagerCall) -> Reply {
        match call {
            ManagerCall::Open { kind, path } => self.open_manager(kind, path),
            ManagerCall::Create { kind, path } => done(OpenLibrary::create(Path::new(&path), kind)),
            ManagerCall::Choose { kind, path } => {
                let chosen = self.library_settings().set_library(kind, path.as_deref().map(Path::new));
                done(chosen.map_err(|error| error.to_string()))
            }
            ManagerCall::LookUp { text } => self.look_up(&text),
            ManagerCall::AllowLookUp { allowed } => self.choose_option(|settings| settings.allow_look_up(allowed)),
            ManagerCall::Options => said(ManagerReply::Options(self.manager_options())),
            ManagerCall::SetProfile(profile) => self.choose_option(|settings| settings.set_profile(&profile)),
            ManagerCall::SetKeyRule(rule) => {
                if !decker_science::bib::is_key_pattern(&rule.pattern) {
                    let why = format!("“{}” is not a key pattern. Example: {}.", rule.pattern, KEY_PATTERNS[0]);
                    return Reply::Failed(why);
                }
                self.choose_option(|settings| settings.set_key_rule(&rule))
            }
            ManagerCall::FollowKeys { place, renamed } => {
                let place = PathBuf::from(place);
                used(&place, self.send_out(Errand::Follow(place.clone(), renamed)))
            }
            ManagerCall::ReadFile { path } => match decker_session::read_references(Path::new(&path)) {
                Ok(text) => said(ManagerReply::Text(text)),
                Err(why) => Reply::Failed(why),
            },
            ManagerCall::Places => said(ManagerReply::Places(self.places_everywhere())),
            ManagerCall::UsedIn { kind, place } => self.used_in(kind, PathBuf::from(place)),
            ManagerCall::Show { kind, path, from } => self.show_library(kind, path, from),
            other => self.library_answer(other),
        }
    }

    /// Answers a call about one library that is open.
    fn library_answer(&self, call: ManagerCall) -> Reply {
        let with = |session: SessionId, ask: &dyn Fn(&OpenLibrary) -> Reply| {
            self.library_of(session).map_or_else(|| unknown(session), |library| ask(&locked(&library)))
        };
        match call {
            ManagerCall::State { session } => with(session, &|open| said(ManagerReply::State(open.state()))),
            ManagerCall::Step { session, back } => self.change_library_of(session, |open| match open.step(back) {
                Ok(_) => said(ManagerReply::State(open.state())),
                Err(why) => Reply::Failed(why),
            }),
            ManagerCall::Export { session, names, form, path } => {
                with(session, &|open| done(open.export(&names, form, Path::new(&path))))
            }
            ManagerCall::ExportText { session, names, form } => with(session, &|open| {
                open.exported(&names, form).map_or_else(Reply::Failed, |text| said(ManagerReply::Text(text)))
            }),
            ManagerCall::Formatted { session, keys, style } => {
                let text = self.library_of(session).map(|library| texts_of(&library, &keys));
                match text {
                    // Outside the lock: a style takes a moment.
                    Some(text) => said(ManagerReply::Formatted(decker_typeset::formatted(&text, &style))),
                    None => unknown(session),
                }
            }
            ManagerCall::OpenPaper { session, key } => {
                with(session, &|open| done(open.pdf_of(&key).and_then(|path| crate::address::open_file(&path))))
            }
            ManagerCall::Proposals { session } => {
                with(session, &|open| said(ManagerReply::Proposals(open.proposals(&self.library_settings()))))
            }
            ManagerCall::Use { session, names, place, clash, insert } => {
                self.use_in(session, names, PathBuf::from(place), clash, insert)
            }
            ManagerCall::NewKeys { session, keys } => with(session, &|open| {
                open.new_keys(&keys).map_or_else(Reply::Failed, |new| said(ManagerReply::NewKeys(new)))
            }),
            ManagerCall::CitedIn { session, keys, also } => match self.library_of(session) {
                Some(library) => {
                    // Outside the lock: the other programs are asked.
                    let path = locked(&library).path().to_path_buf();
                    said(ManagerReply::Cited(self.cited_in(path, keys, also.map(PathBuf::from))))
                }
                None => unknown(session),
            },
            other => self.library_change(other),
        }
    }

    /// Answers a call that changes a library.
    fn library_change(&self, call: ManagerCall) -> Reply {
        let taken = |result: Result<Added, String>| match result {
            Ok(Added { key, new, taken }) => said(ManagerReply::PaperTaken { key, new, taken }),
            Err(why) => Reply::Failed(why),
        };
        match call {
            ManagerCall::TakePaper { session, path } => {
                self.change_library_of(session, |open| taken(open.take_pdf(Path::new(&path))))
            }
            ManagerCall::TakePaperData { session, name, data } => {
                self.change_library_of(session, |open| taken(kept_paper(open, &name, &data)))
            }
            ManagerCall::AttachPaper { session, key, path } => {
                self.change_library_of(session, |open| done(open.attach(&key, Path::new(&path))))
            }
            ManagerCall::TakeFields { session, old, kind, key, fields } => {
                self.change_library_of(session, |open| match open.take_fields(old.as_deref(), kind, key, fields) {
                    Ok(added) => told(Some(added)),
                    Err(why) => Reply::Failed(why),
                })
            }
            ManagerCall::AnswerProposal { session, id, answer } => {
                let settings = self.library_settings();
                self.change_library_of(session, |open| match open.answer(&settings, id, answer) {
                    Ok(added) => told(added),
                    Err(why) => Reply::Failed(why),
                })
            }
            _ => Reply::Failed("This call is not about a library.".to_string()),
        }
    }

    /// Opens a library, the person's own when no path is given.
    fn open_manager(&self, kind: LibraryKind, path: Option<String>) -> Reply {
        let Some(path) = path.map(PathBuf::from).or_else(|| self.library_settings().library(kind)) else {
            return said(ManagerReply::NoLibrary);
        };
        match self.open_library(&path, kind) {
            Ok(session) => match self.library_of(session) {
                Some(library) => said(ManagerReply::Opened { session, state: locked(&library).state() }),
                None => unknown(session),
            },
            Err(why) => Reply::Failed(why),
        }
    }

    /// The choices about libraries.
    fn manager_options(&self) -> ManagerOptions {
        let settings = self.library_settings();
        // The full path, as an open library has it: that is how a window knows it is the person's.
        let place = |kind| settings.library(kind).map(|path| decker_session::full_path(&path).display().to_string());
        ManagerOptions {
            may_look_up: settings.may_look_up(),
            profile: settings.profile(),
            key_rule: settings.key_rule(),
            key_patterns: patterns_shown(),
            key_parts: KEY_PARTS.iter().map(ToString::to_string).collect(),
            styles: STYLES.iter().map(|(name, shown)| ((*name).to_string(), (*shown).to_string())).collect(),
            bibliography: place(LibraryKind::Bibliography),
            notations: place(LibraryKind::Notations),
        }
    }

    /// Makes a choice and gives them all.
    fn choose_option(
        &self,
        choose: impl FnOnce(&decker_session::Settings) -> Result<(), decker_session::SettingsError>,
    ) -> Reply {
        match choose(&self.library_settings()) {
            Ok(()) => said(ManagerReply::Options(self.manager_options())),
            Err(error) => Reply::Failed(error.to_string()),
        }
    }

    /// Asks the registry for a record, when the person allowed it. The one use of the network.
    fn look_up(&self, text: &str) -> Reply {
        let Some(paper) = identifier::find(text) else {
            return Reply::Failed("No DOI or arXiv ID found. A DOI looks like 10.1000/xyz.".to_string());
        };
        if !self.library_settings().may_look_up() {
            return said(ManagerReply::MayNotLookUp);
        }
        // Neither the identifier nor the answer goes to the log: it says what is read.
        log::info!("looking up an identifier");
        let answer = lookup::fetch(registry(), &paper).map_err(|error| error.to_string());
        match answer.and_then(|text| record(&text)) {
            Ok(work) => said(ManagerReply::Found(work)),
            Err(why) => Reply::Failed(why),
        }
    }

    /// The names a document uses, open or not.
    fn used_in(&self, kind: LibraryKind, place: PathBuf) -> Reply {
        match self.send_out(Errand::Used(kind, place.clone())) {
            Done::Names(names) => return said(ManagerReply::Names(names)),
            Done::Failed(why) => return Reply::Failed(why),
            _ => {}
        }
        // Open nowhere: read from the file, in a private copy.
        let reader = Host::new(|_| {}).for_viewing();
        match reader.call(Call::Open { path: place.display().to_string(), author: String::new() }) {
            Reply::Opened { session, .. } => {
                let names = reader.used_by(kind, session);
                reader.call(Call::Close { session });
                said(ManagerReply::Names(names))
            }
            Reply::Failed(why) => Reply::Failed(why),
            _ => Reply::Failed(format!("{} is not a decker document.", place.display())),
        }
    }

    /// Puts entries of a library in an open document.
    fn use_in(&self, session: SessionId, names: Vec<String>, place: PathBuf, clash: OnClash, insert: bool) -> Reply {
        let Some(library) = self.library_of(session) else { return unknown(session) };
        let (kind, text) = {
            let open = locked(&library);
            let kind = open.kind();
            let form = if kind == LibraryKind::Notations { ExportForm::Notations } else { ExportForm::Bibtex };
            match open.exported(&names, form) {
                Ok(text) => (kind, text),
                Err(why) => return Reply::Failed(why),
            }
        };
        used(&place, self.send_out(Errand::Give(place.clone(), Gift { kind, text, names, clash, insert })))
    }

    /// Shows the window of a library: here, in the program that has it, or in one started now.
    fn show_library(&self, kind: LibraryKind, path: Option<String>, from: Option<SessionId>) -> Reply {
        let path = path.map(PathBuf::from).or_else(|| self.library_settings().library(kind));
        let path = path.map(|path| decker_session::full_path(&path));
        let from = from.and_then(|session| {
            self.opened_places().into_iter().find(|one| one.session == session).map(|one| one.place)
        });
        let shown = Shown { kind, path, from };
        match self.send_out(Errand::Show(shown.clone())) {
            Done::Shown => return Reply::Done,
            Done::Failed(why) => return Reply::Failed(why),
            _ => {}
        }
        match self.libraries.neighbors.get() {
            Some(others) => done(others.start(&shown)),
            None => Reply::Failed("Could not open the library window from here.".to_string()),
        }
    }
}

/// The entries of these keys as BibTeX that stands alone.
fn texts_of(library: &Shared, keys: &[String]) -> String {
    let open = locked(library);
    let source = open.bibliography();
    keys.iter().filter_map(|key| source?.public_text(key)).collect::<Vec<_>>().join("\n")
}

/// Keeps a PDF that came as bytes beside the library, and takes it.
fn kept_paper(open: &mut OpenLibrary, name: &str, data: &str) -> Result<Added, String> {
    use base64::Engine as _;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(data)
        .map_err(|error| format!("Could not read the file: {error}"))?;
    // The last part of the name alone: a name cannot lead out of the folder.
    let name = Path::new(name).file_name().ok_or("The file has no name.")?;
    let folder = open.path().parent().unwrap_or(Path::new(".")).join(PAPERS);
    std::fs::create_dir_all(&folder).map_err(|error| decker_disk::not_saved(&folder, &error))?;
    let mut place = folder.join(name);
    let mut rank = 2;
    // A file of the same name with the same bytes is the same file.
    while place.exists() && std::fs::read(&place).is_ok_and(|there| there != bytes) {
        let stem = Path::new(name).file_stem().unwrap_or(name).to_string_lossy().into_owned();
        place = folder.join(format!("{stem}-{rank}.pdf"));
        rank += 1;
    }
    let new = !place.exists();
    if new {
        std::fs::write(&place, &bytes).map_err(|error| decker_disk::not_saved(&place, &error))?;
    }
    open.take_pdf(&place).inspect_err(|_| {
        // Not a PDF: nothing is left behind.
        if new {
            let _ = std::fs::remove_file(&place);
        }
    })
}
