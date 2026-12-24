//! Noticing what other programs write: a library changed in JabRef, in the window of a
//! document, by a sync; proposals left by an assistant.
//!
//! One thread looks at the dates of the few files concerned, once a second. The systems have
//! ways to be told of a change instead; they differ, they miss files on network drives and in
//! synced folders, where these libraries often are, and a look at three dates costs nothing.

use std::collections::HashMap;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, SystemTime};

use decker_session::{Event, LibraryKind, Proposals, Settings};

use super::{locked, Libraries};
use crate::host::{Host, Pusher};
use crate::messages::{Push, SessionId};

/// How often the files are looked at.
const LOOK: Duration = Duration::from_millis(1000);

/// When a file was written, and its length.
type Stamp = Option<(SystemTime, u64)>;

/// The dates seen at the last look.
#[derive(Default)]
struct Seen {
    /// The person's own libraries.
    own: HashMap<&'static str, Stamp>,
    /// The proposals for each open library.
    proposals: HashMap<SessionId, Stamp>,
}

impl Host {
    /// Starts the thread that watches, once. It ends when nothing is left to watch.
    pub(super) fn watch_libraries(&self) {
        let mut watched = locked(&self.libraries.watched);
        if *watched {
            return;
        }
        *watched = true;
        // The thread holds the libraries weakly: it ends with the host.
        let libraries = Arc::downgrade(&self.libraries);
        let (pusher, settings) = (Arc::clone(&self.pusher), self.library_settings());
        let mut seen = Seen::default();
        seen.look(&self.libraries, &settings);
        thread::spawn(move || loop {
            thread::sleep(LOOK);
            let Some(libraries) = libraries.upgrade() else { return };
            let idle = locked(&libraries.open).is_empty() && locked(&libraries.asked).is_empty();
            if idle {
                *locked(&libraries.watched) = false;
                return;
            }
            tell(&libraries, &settings, &mut seen, &pusher);
        });
    }

    /// Forgets a document that is closed.
    pub(crate) fn forget_library_looks(&self, session: SessionId) {
        locked(&self.libraries.asked).remove(&session);
    }
}

/// The two kinds of libraries, with a name for each.
const KINDS: [(&str, LibraryKind); 2] =
    [("bibliography", LibraryKind::Bibliography), ("notations", LibraryKind::Notations)];

impl Seen {
    /// Notes the dates, and says which of the person's own libraries and which proposals changed.
    fn look(&mut self, libraries: &Libraries, settings: &Settings) -> (Vec<LibraryKind>, Vec<SessionId>) {
        let mut own = Vec::new();
        for (name, kind) in KINDS {
            let now = settings.library(kind).and_then(|path| {
                let metadata = std::fs::metadata(path).ok()?;
                Some((metadata.modified().ok()?, metadata.len()))
            });
            if self.own.insert(name, now).is_some_and(|before| before != now) {
                own.push(kind);
            }
        }
        let mut proposed = Vec::new();
        let open = locked(&libraries.open).clone();
        self.proposals.retain(|session, _| open.contains_key(session));
        for (session, library) in open {
            let now = Proposals::of(settings, locked(&library).path()).stamp();
            // A library not looked at before: what is proposed may have come since its window
            // asked, so the window is told of it.
            if self.proposals.insert(session, now).unwrap_or_default() != now {
                proposed.push(session);
            }
        }
        (own, proposed)
    }
}

/// Looks once, and tells the windows what changed.
fn tell(libraries: &Libraries, settings: &Settings, seen: &mut Seen, pusher: &Pusher) {
    let (own, proposed) = seen.look(libraries, settings);
    let push = |session, kind| pusher(Push { session, event: Event::Library(kind) });
    for (session, library) in locked(&libraries.open).clone() {
        let (changed, kind) = {
            let mut open = locked(&library);
            (open.look(), open.kind())
        };
        if changed || proposed.contains(&session) {
            push(session, kind);
        }
    }
    let asked: Vec<SessionId> = locked(&libraries.asked).iter().copied().collect();
    for kind in own {
        asked.iter().for_each(|session| push(*session, kind));
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use decker_session::{OpenLibrary, ProposalKind};

    use super::*;

    /// A window asks what is proposed when it opens its library; the first look comes up to a
    /// second later. What an assistant proposes between the two must still be told.
    #[test]
    fn a_proposal_that_comes_before_the_first_look_is_told() {
        let home = tempfile::tempdir().expect("a folder");
        let settings = Settings::at(Some(home.path().join("settings")));
        let file = home.path().join("library.bib");
        std::fs::write(&file, "@book{doe,\n  title = {Tides},\n}\n").expect("written");
        let library = OpenLibrary::open(&file, LibraryKind::Bibliography).expect("opened");
        let libraries = Libraries::default();
        locked(&libraries.open).insert(SessionId(1), Arc::new(Mutex::new(library)));

        assert!(Seen::default().look(&libraries, &settings).1.is_empty(), "nothing is proposed yet");
        let what = ProposalKind::Entry { key: None, new_key: None, kind: Some("book".into()), fields: Vec::new() };
        Proposals::of(&settings, &file).add("Stub", "", what).expect("proposed");
        let mut seen = Seen::default();
        assert_eq!(seen.look(&libraries, &settings).1, [SessionId(1)], "told at the first look");
        assert!(seen.look(&libraries, &settings).1.is_empty(), "and once");
    }
}
