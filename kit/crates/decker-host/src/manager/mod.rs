//! The windows of the libraries: a `.bib` file or a notation file open by itself, in decker
//! Library or in a page of `decker serve`.
//!
//! | File | Contents |
//! | --- | --- |
//! | `mod.rs` | the libraries that are open, and their part of the calls a document's manager makes |
//! | `messages.rs` | [`ManagerCall`], [`ManagerReply`] |
//! | `answers.rs` | the answers to them |
//! | `attached.rs` | those about files: dropped, attached, stored in one folder |
//! | `citing.rs` | where the entries are cited, and the documents that follow a new key |
//! | `errands.rs` | what the programs of a person do for each other |
//! | `pictures.rs` | the calls about a library of pictures |
//! | `watch.rs` | the thread that notices what other programs write |
//!
//! A library has a number like a document ([`SessionId`]) and pushes like one: after every
//! change, whoever made it, its windows are told ([`decker_session::Event::Library`]) and ask
//! for the entries again.

mod answers;
mod attached;
mod citing;
mod errands;
mod messages;
mod pictures;
mod watch;

use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};

use decker_session::{Event, LibraryKind, OpenLibrary, Settings};

pub use citing::Citing;
pub use errands::{Done, Errand, Gift, Neighbors, OpenPlace, Shown};
pub use messages::{ManagerCall, ManagerOptions, ManagerReply, TextsHere};

use crate::host::{unknown, Host};
use crate::messages::{Call, Push, Reply, SessionId};

/// A library that is open. Each has its own lock: a large one does not hold up the others.
type Shared = Arc<Mutex<OpenLibrary>>;

/// The libraries of a host.
#[derive(Default)]
pub(crate) struct Libraries {
    /// Those that are open, by number.
    open: Mutex<HashMap<SessionId, Shared>>,
    /// The documents whose windows look at the person's own libraries: told when one changes.
    asked: Mutex<HashSet<SessionId>>,
    /// Whether the thread that watches the files runs.
    watched: Mutex<bool>,
    /// The other programs of the person.
    neighbors: OnceLock<Arc<dyn Neighbors>>,
    /// What shows a window of a library, in the program that has them.
    shows: OnceLock<errands::Shows>,
    /// The small pictures made for the lists of the libraries of pictures.
    small: Mutex<pictures::SmallPictures>,
    /// Where the libraries are named, when not in the person's settings: for the tests.
    settings: OnceLock<Settings>,
}

/// A lock, taken all the same when a thread that held it failed.
fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Host {
    /// The library of a number.
    fn library_of(&self, session: SessionId) -> Option<Shared> {
        locked(&self.libraries.open).get(&session).cloned()
    }

    /// The numbers of the open libraries.
    pub(crate) fn library_ids(&self) -> Vec<SessionId> {
        locked(&self.libraries.open).keys().copied().collect()
    }

    /// Opens a library file, and gives its number.
    fn open_library(&self, path: &Path, kind: LibraryKind) -> Result<SessionId, String> {
        let mut open = OpenLibrary::open(path, kind)?;
        open.use_settings(self.library_settings());
        let session = self.next_id();
        locked(&self.libraries.open).insert(session, Arc::new(Mutex::new(open)));
        self.watch_libraries();
        Ok(session)
    }

    /// Changes a library and tells its windows. The number of the revision says whether the
    /// change did something.
    fn change_library_of(&self, session: SessionId, change: impl FnOnce(&mut OpenLibrary) -> Reply) -> Reply {
        let Some(library) = self.library_of(session) else { return unknown(session) };
        let (reply, kind, path, changed) = {
            let mut open = locked(&library);
            let before = open.state().revision;
            let reply = change(&mut open);
            (reply, open.kind(), open.path().to_path_buf(), open.state().revision != before)
        };
        if changed {
            // The other windows on the same file, and this one. Documents that look at it are
            // told by the watch.
            for (id, other) in locked(&self.libraries.open).clone() {
                let same = id == session || {
                    let mut other = locked(&other);
                    other.path() == path && other.look()
                };
                if same {
                    (self.pusher)(Push { session: id, event: Event::Library(kind) });
                }
            }
        }
        reply
    }

    /// Answers the calls about a library that is open by itself. Any other call is given back.
    pub(crate) fn manager_call(&self, call: Call) -> Result<Reply, Call> {
        let session = match &call {
            Call::Manager(_) => {
                let Call::Manager(asked) = call else { return Err(call) };
                return Ok(self.manager_answer(asked));
            }
            Call::Library { session, .. } | Call::NotationLibrary { session, .. } => {
                // A document looks at the person's library: its windows hear of its changes.
                locked(&self.libraries.asked).insert(*session);
                self.watch_libraries();
                return Err(call);
            }
            Call::BibEntries { session }
            | Call::ChangeBibEntries { session, .. }
            | Call::Notations { session }
            | Call::ChangeNotations { session, .. }
            | Call::ReadPreamble { session, .. }
            | Call::MakeKey { session, .. }
            | Call::Close { session } => *session,
            _ => return Err(call),
        };
        let Some(library) = self.library_of(session) else { return Err(call) };
        Ok(match call {
            Call::BibEntries { .. } => Reply::BibEntries(Box::new(locked(&library).bib_entries_view())),
            Call::MakeKey { entry, old, .. } => Reply::KeyMade(locked(&library).key_for(&entry, old.as_deref())),
            Call::Notations { .. } => Reply::Notations(Box::new(locked(&library).notations_view())),
            Call::ChangeBibEntries { change, .. } => {
                self.change_library_of(session, |open| match open.change_bib_entries(*change) {
                    Ok(done) => Reply::BibEntriesChanged(Box::new(done)),
                    Err(why) => Reply::Failed(why),
                })
            }
            Call::ChangeNotations { change, .. } => match crate::notations::completed(*change) {
                Err(why) => Reply::Failed(why),
                Ok(change) => self.change_library_of(session, |open| match open.change_notations(change) {
                    Ok(done) => Reply::NotationsChanged(Box::new(done)),
                    Err(why) => Reply::Failed(why),
                }),
            },
            Call::ReadPreamble { text, .. } => {
                let set = locked(&library).notation_source().and_then(|source| source.set().ok());
                Reply::PreambleRead(crate::notations::reviewed(&text, set.as_ref()))
            }
            _ => {
                locked(&self.libraries.open).remove(&session);
                Reply::Done
            }
        })
    }

    /// The settings the libraries are named in.
    pub fn library_settings(&self) -> Settings {
        self.libraries.settings.get().cloned().unwrap_or_else(Settings::standard)
    }

    /// Names the libraries in other settings than the person's: what the tests use.
    pub fn use_library_settings(&self, settings: Settings) {
        let _ = self.libraries.settings.set(settings);
    }
}
