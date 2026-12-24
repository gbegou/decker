//! What one decker program does for another: say which documents it has open, put an entry in
//! one of them, bring the window of a library to the front.
//!
//! The programs of a person are apart: decker Write, decker Stage, decker Library, each with
//! its [`Host`]. An [`Errand`] is what one asks of the others; [`Host::errand`] does it where it
//! arrives. How it travels is not known here: a program gives its host a [`Neighbors`], which
//! `decker-mcp` implements over the link its apps have for assistants.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use decker_session::{BibChange, LibraryKind, NotationChange, Selection, SlideInput};
use decker_text::{Citation, CitationForm, CitationItem, Inline, InlineKind, Text};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::host::Host;
use crate::messages::{Call, OpenedKind, Reply, SessionId};

/// A document or a presentation that is open in some app.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct OpenPlace {
    /// The full path of its file or folder.
    pub place: String,
    /// The name to show.
    pub name: String,
    /// What it is.
    pub kind: OpenedKind,
}

/// Entries given to a document.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Gift {
    /// What they are.
    pub kind: LibraryKind,
    /// Them, as BibTeX or as a notation file.
    pub text: String,
    /// Their keys or names.
    pub names: Vec<String>,
    /// Whether they take the place of those the document has differently.
    pub replace: bool,
    /// Whether to cite them, or put the notation, at the caret.
    pub insert: bool,
}

/// What a program asks of another one.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", content = "value")]
pub enum Errand {
    /// What it has open.
    Places,
    /// What the document at a full path cites, or the notations it uses.
    Used(LibraryKind, PathBuf),
    /// To put entries in the document at a full path.
    Give(PathBuf, Gift),
    /// To show the window of a library.
    Show(Shown),
}

/// Which library to show.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Shown {
    /// What it holds.
    pub kind: LibraryKind,
    /// Its full path; `None` for the window that offers to choose one.
    pub path: Option<PathBuf>,
    /// The full path of the document that asks.
    pub from: Option<PathBuf>,
}

/// What became of an [`Errand`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", content = "value")]
pub enum Done {
    /// It is not for this program: the document is not open here, it has no such windows.
    NotHere,
    /// What is open.
    Places(Vec<OpenPlace>),
    /// Keys or names of notations.
    Names(Vec<String>),
    /// What was given; the names the document has differently, which were left.
    Given(Vec<String>),
    /// The window is shown.
    Shown,
    /// It could not be done, with why.
    Failed(String),
}

/// The other programs of the person.
pub trait Neighbors: Send + Sync {
    /// Asks an errand of each that runs, and gives what each did.
    fn ask(&self, errand: &Errand) -> Vec<Done>;
    /// Starts the program that has the windows of the libraries, on one.
    ///
    /// # Errors
    ///
    /// A sentence when it is not installed or cannot be started.
    fn start(&self, shown: &Shown) -> Result<(), String>;
}

/// What shows a window of a library in this program.
pub(crate) type Shows = Arc<dyn Fn(&Shown) + Send + Sync>;

/// The name of a file or a folder, to show.
fn name_of(place: &Path) -> String {
    place.file_name().map_or_else(|| place.display().to_string(), |name| name.to_string_lossy().into_owned())
}

/// A citation of entries.
fn citation(keys: &[String]) -> Text {
    let item = |key: &String| CitationItem { key: key.clone(), prefix: String::new(), locator: String::new() };
    let citation = Citation { items: keys.iter().map(item).collect(), form: CitationForm::Parenthetical };
    Text::from_inlines(vec![Inline::new(InlineKind::Citation(citation))])
}

impl Host {
    /// Gives this host the other programs of the person.
    pub fn set_neighbors(&self, neighbors: Arc<dyn Neighbors>) {
        let _ = self.libraries.neighbors.set(neighbors);
    }

    /// Says how a window of a library is shown in this program: only decker Library has them.
    pub fn on_show(&self, show: impl Fn(&Shown) + Send + Sync + 'static) {
        let _ = self.libraries.shows.set(Arc::new(show));
    }

    /// Does an errand here.
    pub fn errand(&self, errand: Errand) -> Done {
        match errand {
            Errand::Places => Done::Places(self.places_here()),
            Errand::Used(kind, place) => match self.session_at(&place) {
                Some((session, _)) => Done::Names(self.used_by(kind, session)),
                None => Done::NotHere,
            },
            Errand::Give(place, gift) => match self.session_at(&place) {
                Some((session, OpenedKind::Presentation)) => self.give_presentation(session, gift),
                Some((session, _)) => self.give_document(session, gift),
                None => Done::NotHere,
            },
            Errand::Show(shown) => match self.libraries.shows.get() {
                Some(show) => {
                    show(&shown);
                    Done::Shown
                }
                None => Done::NotHere,
            },
        }
    }

    /// Asks an errand here, then of the other programs, until one has done it.
    pub(super) fn send_out(&self, errand: Errand) -> Done {
        match self.errand(errand.clone()) {
            Done::NotHere => {}
            done => return done,
        }
        let answers = self.libraries.neighbors.get().map(|others| others.ask(&errand)).unwrap_or_default();
        answers.into_iter().find(|done| *done != Done::NotHere).unwrap_or(Done::NotHere)
    }

    /// What is open here.
    fn places_here(&self) -> Vec<OpenPlace> {
        let open = |one: crate::OpenedPlace| OpenPlace {
            name: name_of(&one.place),
            place: one.place.display().to_string(),
            kind: one.kind,
        };
        self.opened_places().into_iter().map(open).collect()
    }

    /// What is open here and elsewhere, each once.
    pub(super) fn places_everywhere(&self) -> Vec<OpenPlace> {
        let mut places = self.places_here();
        let answers = self.libraries.neighbors.get().map(|others| others.ask(&Errand::Places)).unwrap_or_default();
        for done in answers {
            let Done::Places(theirs) = done else { continue };
            for one in theirs {
                if !places.iter().any(|known| known.place == one.place) {
                    places.push(one);
                }
            }
        }
        places
    }

    /// The session here of the document at a full path.
    fn session_at(&self, place: &Path) -> Option<(SessionId, OpenedKind)> {
        let place = decker_session::full_path(place);
        self.opened_places().into_iter().find(|one| one.place == place).map(|one| (one.session, one.kind))
    }

    /// What an open document cites, or the notations it uses, each once.
    pub(super) fn used_by(&self, kind: LibraryKind, session: SessionId) -> Vec<String> {
        let document = self.on_document(session, move |open| (names_in(open, kind), None));
        document
            .or_else(|| self.on_presentation(session, move |open| (names_in_slides(open, kind), false)))
            .unwrap_or_default()
    }

    /// Puts entries in an open document, as its own manager would.
    fn give_document(&self, session: SessionId, gift: Gift) -> Done {
        let Gift { kind, text, names, replace, insert } = gift;
        let nowhere = |open: &mut decker_session::OpenDocument| (*open.selection() == Selection::Nothing, None);
        if insert && self.on_document(session, nowhere) == Some(true) {
            return Done::Failed("Place the cursor in the document first.".to_string());
        }
        let reply = match kind {
            LibraryKind::Bibliography => {
                let change = Box::new(BibChange::Take { text, replace, cite: insert });
                self.call(Call::ChangeBibEntries { session, file: None, change })
            }
            LibraryKind::Notations => {
                let change = Box::new(NotationChange::Take { text, names, replace, insert });
                self.call(Call::ChangeNotations { session, change })
            }
        };
        match reply {
            Reply::BibEntriesChanged(done) => Done::Given(done.clashes),
            Reply::NotationsChanged(done) => Done::Given(done.clashes),
            Reply::Failed(why) => Done::Failed(why),
            _ => Done::NotHere,
        }
    }

    /// Puts entries in an open presentation. What it has already stays as it is.
    fn give_presentation(&self, session: SessionId, gift: Gift) -> Done {
        if gift.kind == LibraryKind::Notations {
            return Done::Failed(
                "Could not add notations to a presentation: decker Stage does not support it yet. Export the \
                 notations, then add the file to the presentation folder."
                    .to_string(),
            );
        }
        let change = Box::new(BibChange::Import { text: gift.text });
        let added = match self.call(Call::ChangeBibEntries { session, file: None, change }) {
            Reply::BibEntriesChanged(done) => done,
            Reply::Failed(why) => return Done::Failed(why),
            _ => return Done::NotHere,
        };
        if gift.insert {
            // An entry that was there under another key is cited by that key.
            let duplicates = added.import.as_ref().map(|import| import.duplicates.clone()).unwrap_or_default();
            let known = |key: &String| duplicates.iter().find(|one| one.key == *key).map(|one| one.of.clone());
            let keys: Vec<String> = gift.names.iter().map(|key| known(key).unwrap_or_else(|| key.clone())).collect();
            let input = SlideInput::Put(citation(&keys));
            if let Reply::Failed(why) = self.call(Call::SlidesInput { session, input }) {
                return Done::Failed(why);
            }
        }
        Done::Given(Vec::new())
    }
}

/// What a document cites, or the notations it uses.
fn names_in(open: &decker_session::OpenDocument, kind: LibraryKind) -> Vec<String> {
    let names: Vec<String> = match kind {
        LibraryKind::Bibliography => open.document().citation_uses().into_iter().map(|used| used.key).collect(),
        LibraryKind::Notations => {
            let seen = decker_session::notations(open.document(), open.companions().notations.as_ref(), None);
            let used = seen.rows.into_iter().filter(|row| !row.uses.is_empty()).map(|row| row.entry.name);
            used.collect()
        }
    };
    each_once(names)
}

/// The entries of the files of a presentation that its text names.
fn names_in_slides(open: &decker_session::OpenPresentation, kind: LibraryKind) -> Vec<String> {
    let companions = open.companions();
    let known: Vec<String> = match kind {
        LibraryKind::Bibliography => {
            let files = companions.bibliography.iter();
            files.flat_map(|file| file.file.entries().map(|entry| entry.key.clone())).collect()
        }
        LibraryKind::Notations => {
            let set = companions.notations.iter();
            set.flat_map(|set| set.notations.iter().map(|one| one.name.clone())).collect()
        }
    };
    let text = open.source().unwrap_or_default();
    let part = |c: char| c.is_alphanumeric() || "_-:./+".contains(c);
    let words: std::collections::HashSet<&str> =
        text.split(|c: char| !part(c)).map(|word| word.trim_end_matches(['.', ':', '/', '-'])).collect();
    each_once(known.into_iter().filter(|name| words.contains(name.as_str())).collect())
}

/// The names without repeats, in the order they came.
fn each_once(names: Vec<String>) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    names.into_iter().filter(|name| seen.insert(name.clone())).collect()
}
