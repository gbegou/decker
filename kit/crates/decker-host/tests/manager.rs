//! The windows of the libraries: a library without a document, two programs that work together.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use decker_host::{
    Area, Call, Errand, ErrandDone, Host, ManagerCall, ManagerReply, Neighbors, Push, Reply, SessionId, Shown,
};
use decker_session::{
    BibChange, Event, ExportForm, Input, Key, LibraryKind, OnClash, ProposalKind, Proposals, Settings,
};
use serde_json::json;

/// A small library.
const TEXT: &str = "@article{roe, title = {Tides}, author = {Roe, Anna}, journal = {J. Made Up}, year = 2001, \
comment = {Mine.}, doi = {10.5555/1}}\n@book{poe, title = {Waves}, author = {Poe, Bo}, publisher = {P}, year = 2002}\n";

/// A program: its host, what it pushes, its settings and its files.
struct Program {
    /// The host.
    host: Host,
    /// The pushes.
    pushes: Receiver<Push>,
    /// The folder of everything it has.
    place: PathBuf,
}

/// A program in a folder.
fn program(place: &Path) -> Program {
    let (told, pushes) = channel();
    let host = Host::new(move |push| drop(told.send(push))).with_area(Area::at(&place.join("area")));
    host.use_library_settings(Settings::at(Some(place.join("config"))));
    Program { host, pushes, place: place.to_path_buf() }
}

impl Program {
    /// The answer to a call of a library's window.
    fn asks(&self, call: ManagerCall) -> ManagerReply {
        match self.host.call(Call::Manager(call)) {
            Reply::Manager(reply) => *reply,
            other => panic!("{other:?}"),
        }
    }

    /// Opens a library.
    fn opens(&self, path: Option<&Path>, kind: LibraryKind) -> SessionId {
        let path = path.map(|path| path.display().to_string());
        match self.asks(ManagerCall::Open { kind, path }) {
            ManagerReply::Opened { session, .. } => session,
            other => panic!("{other:?}"),
        }
    }

    /// Opens a document that cites `poe`, and gives its session and its folder.
    fn opens_document(&self) -> (SessionId, PathBuf) {
        let folder = self.place.join("paper");
        std::fs::create_dir_all(&folder).expect("made");
        std::fs::write(folder.join("document.md"), "# Title\n\nAs shown [@poe].\n").expect("written");
        match self.host.call(Call::Open { path: folder.display().to_string(), author: "A".into() }) {
            Reply::Opened { session, .. } => (session, decker_session::full_path(&folder)),
            other => panic!("{other:?}"),
        }
    }

    /// Waits for the push that says that a library changed.
    fn hears(&self, session: SessionId) {
        loop {
            let push = self.pushes.recv_timeout(Duration::from_secs(20)).expect("a push in time");
            if push.session == session && matches!(push.event, Event::Library(_)) {
                return;
            }
        }
    }

    /// The keys of a library or a document.
    fn keys(&self, session: SessionId) -> Vec<String> {
        match self.host.call(Call::BibEntries { session }) {
            Reply::BibEntries(entries) => entries.entries.into_iter().map(|entry| entry.key).collect(),
            other => panic!("{other:?}"),
        }
    }
}

/// A library file in a folder.
fn library(place: &Path) -> PathBuf {
    let path = place.join("all.bib");
    std::fs::write(&path, TEXT).expect("written");
    path
}

/// The other programs of a test: hosts in the same process.
struct Others {
    /// The hosts.
    hosts: Vec<Host>,
    /// The windows that were started.
    started: Arc<Mutex<Vec<Shown>>>,
}

impl Neighbors for Others {
    fn ask(&self, errand: &Errand) -> Vec<ErrandDone> {
        // As over the real link, everything travels as JSON.
        let text = serde_json::to_string(errand).expect("JSON");
        self.hosts.iter().map(|host| host.errand(serde_json::from_str(&text).expect("read"))).collect()
    }

    fn start(&self, shown: &Shown) -> Result<(), String> {
        self.started.lock().expect("free").push(shown.clone());
        Ok(())
    }
}

#[test]
fn a_library_is_chosen_opened_changed_and_exported_without_a_document() {
    let place = tempfile::tempdir().expect("a folder");
    let one = program(place.path());
    let kind = LibraryKind::Bibliography;
    assert_eq!(one.asks(ManagerCall::Open { kind, path: None }), ManagerReply::NoLibrary);
    let path = library(place.path()).display().to_string();
    assert_eq!(one.host.call(Call::Manager(ManagerCall::Choose { kind, path: Some(path) })), Reply::Done);
    let session = one.opens(None, kind);
    assert_eq!(one.keys(session), ["roe", "poe"]);
    let change = Box::new(BibChange::Remove { key: "poe".into() });
    assert!(matches!(
        one.host.call(Call::ChangeBibEntries { session, file: None, change }),
        Reply::BibEntriesChanged(_)
    ));
    one.hears(session);
    let ManagerReply::State(state) = one.asks(ManagerCall::Step { session, back: true }) else { panic!("a state") };
    assert_eq!((state.undo, state.redo.as_deref()), (None, Some("Delete entry")));
    let (names, form) = (vec!["roe".to_string()], ExportForm::Bibtex);
    let ManagerReply::Text(text) = one.asks(ManagerCall::ExportText { session, names, form }) else { panic!("text") };
    assert!(text.contains("Tides") && !text.contains("Mine."), "{text}");
    let formatted = ManagerCall::Formatted { session, keys: vec!["roe".into()], style: "apa".into() };
    let ManagerReply::Formatted(shown) = one.asks(formatted) else { panic!("entries") };
    assert!(shown[0].1.contains("(2001)"), "{shown:?}");
    assert_eq!(one.host.call(Call::Close { session }), Reply::Done);
    assert!(matches!(one.host.call(Call::BibEntries { session }), Reply::Failed(_)));
}

#[test]
fn what_is_written_elsewhere_and_what_is_proposed_reach_the_window() {
    let place = tempfile::tempdir().expect("a folder");
    let one = program(place.path());
    let path = library(place.path());
    let session = one.opens(Some(&path), LibraryKind::Bibliography);
    std::fs::write(&path, format!("{TEXT}@misc{{new, title = {{N}}}}\n")).expect("written");
    one.hears(session);
    assert_eq!(one.keys(session), ["roe", "poe", "new"]);
    let settings = Settings::at(Some(place.path().join("config")));
    let what = ProposalKind::Entry { key: Some("poe".into()), new_key: None, kind: None, fields: vec![] };
    Proposals::of(&settings, &path).add("Helper", "", what).expect("kept");
    one.hears(session);
    let ManagerReply::Proposals(list) = one.asks(ManagerCall::Proposals { session }) else { panic!("a list") };
    assert_eq!(list.len(), 1);
}

#[test]
fn nothing_is_looked_up_before_the_person_allows_it() {
    let place = tempfile::tempdir().expect("a folder");
    let one = program(place.path());
    let look = |text: &str| one.host.call(Call::Manager(ManagerCall::LookUp { text: text.into() }));
    assert_eq!(look("doi:10.5555/12345678"), Reply::Manager(Box::new(ManagerReply::MayNotLookUp)));
    assert!(matches!(look("nothing here"), Reply::Failed(_)));
}

#[test]
fn an_entry_goes_to_the_document_another_program_has_open() {
    let (here, there) = (tempfile::tempdir().expect("a folder"), tempfile::tempdir().expect("a folder"));
    let (managers, write) = (program(here.path()), program(there.path()));
    let (document, folder) = write.opens_document();
    let started = Arc::default();
    managers.host.set_neighbors(Arc::new(Others { hosts: vec![write.host.clone()], started }));
    let session = managers.opens(Some(&library(here.path())), LibraryKind::Bibliography);

    let ManagerReply::Places(places) = managers.asks(ManagerCall::Places) else { panic!("places") };
    assert_eq!(places.iter().map(|one| PathBuf::from(&one.place)).collect::<Vec<_>>(), [folder]);
    let place = places[0].place.clone();
    let used = ManagerCall::UsedIn { kind: LibraryKind::Bibliography, place: place.clone() };
    assert_eq!(managers.asks(used), ManagerReply::Names(vec!["poe".into()]));

    let give = |names: &[&str], clash| {
        let names = names.iter().map(ToString::to_string).collect();
        managers.asks(ManagerCall::Use { session, names, place: place.clone(), clash, insert: true })
    };
    let ask = ManagerCall::Use {
        session,
        names: vec!["roe".into()],
        place: place.clone(),
        clash: OnClash::Ask,
        insert: true,
    };
    // Nobody has clicked in the document: there is no place for the citation.
    assert!(matches!(managers.host.call(Call::Manager(ask)), Reply::Failed(why) if why.contains("first")));
    write.host.call(Call::Input {
        session: document,
        input: Input::Key { key: Key::DocumentEnd, extend: false, word: false },
    });
    assert_eq!(give(&["roe"], OnClash::Ask), given(&[]));
    assert_eq!(write.keys(document), ["roe"]);
    let Reply::Source(text) = write.host.call(Call::Source { session: document }) else { panic!("a text") };
    assert!(text.contains("@roe"), "it is cited: {text}");
    let bib = std::fs::read_to_string(there.path().join("paper").join("references.bib")).expect("read");
    assert!(!bib.contains("Mine."), "what is the person's stays in the library: {bib}");

    // The library changes: the document has another version, which is left until asked.
    let change = Box::new(BibChange::Remove { key: "poe".into() });
    managers.host.call(Call::ChangeBibEntries { session, file: None, change });
    let fields = vec![decker_session::BibEntryField { name: "title".into(), value: "Tides at sea".into(), raw: false }];
    managers.asks(ManagerCall::TakeFields {
        session,
        old: Some("roe".into()),
        kind: None,
        key: None,
        fields,
        group: None,
    });
    assert_eq!(give(&["roe"], OnClash::Ask), given(&["roe"]));
    assert_eq!(give(&["roe"], OnClash::Replace), given(&[]));
}

/// What a document answers when nothing got another key.
fn given(clashes: &[&str]) -> ManagerReply {
    ManagerReply::Used { clashes: clashes.iter().map(ToString::to_string).collect(), renamed: vec![], credited: false }
}

#[test]
fn where_a_key_is_cited_is_known_before_it_changes_and_an_open_document_follows() {
    let (here, there) = (tempfile::tempdir().expect("a folder"), tempfile::tempdir().expect("a folder"));
    let (managers, write) = (program(here.path()), program(there.path()));
    let (document, folder) = write.opens_document();
    // A document that is closed, and one that is open in no program that can be asked.
    let closed = there.path().join("closed");
    std::fs::create_dir_all(&closed).expect("made");
    std::fs::write(closed.join("document.md"), "See @poe, [@poe; @roe].\n").expect("written");
    managers.host.set_neighbors(Arc::new(Others { hosts: vec![write.host.clone()], started: Arc::default() }));
    let session = managers.opens(Some(&library(here.path())), LibraryKind::Bibliography);
    let keys = vec!["roe".to_string(), "poe".to_string()];
    let ManagerReply::NewKeys(new) = managers.asks(ManagerCall::NewKeys { session, keys: keys.clone() }) else {
        panic!("the keys")
    };
    let expected = [("roe", "roe2001tides"), ("poe", "poe2002waves")];
    assert_eq!(new, expected.map(|(from, to)| (from.to_string(), to.to_string())));

    let also = Some(closed.display().to_string());
    let ManagerReply::Cited(cited) = managers.asks(ManagerCall::CitedIn { session, keys: keys.clone(), also }) else {
        panic!("where")
    };
    let told: Vec<_> = cited.iter().map(|one| (one.place.name.as_str(), one.counts.clone(), one.follows)).collect();
    let twice = vec![("roe".to_string(), 1), ("poe".to_string(), 2)];
    assert_eq!(told, [("paper", vec![("poe".to_string(), 1)], true), ("closed", twice, false)]);

    let place = folder.display().to_string();
    let follow = ManagerCall::FollowKeys { place, renamed: new.clone() };
    assert_eq!(
        managers.asks(follow),
        ManagerReply::Used { clashes: vec![], renamed: vec![new[1].clone()], credited: false }
    );
    let Reply::Source(text) = write.host.call(Call::Source { session: document }) else { panic!("a text") };
    assert!(text.contains("[@poe2002waves]"), "{text}");
}

#[test]
fn a_presentation_that_has_the_key_cites_the_entry_that_comes_by_its_new_one() {
    let home = tempfile::tempdir().expect("a folder");
    let app = program(home.path());
    // A call given as JSON, as a window of slides makes it.
    let call = |call: serde_json::Value| {
        let call: Call = serde_json::from_value(call).expect("a call the host knows");
        serde_json::to_value(app.host.call(call)).expect("a reply is JSON")
    };
    let talk = home.path().join("talk");
    call(json!({"type": "CreatePresentation", "value": {"path": talk, "title": "Tides", "theme": "Ocean"}}));
    let slides = call(json!({"type": "Open", "value": {"path": talk, "author": "A"}}))["value"]["session"].clone();
    let mine = json!({"type": "Import", "value": {"text": "@misc{poe, title = {Mine}}"}});
    call(json!({"type": "ChangeBibEntries", "value": {"session": slides, "file": null, "change": mine}}));
    let model = || call(json!({"type": "SlidesModel", "value": {"session": slides}}))["value"].clone();
    let title = model()["slides"][0]["elements"][0]["id"].clone();
    let caret = json!({"element": title, "part": {"type": "Paragraph", "value": 0}, "offset": 5});
    let selection = json!({"type": "Text", "value": {"from": caret, "to": caret}});
    call(json!({"type": "SlidesSelect", "value": {"session": slides, "selection": selection}}));

    let session = app.opens(Some(&library(home.path())), LibraryKind::Bibliography);
    let ManagerReply::Places(places) = app.asks(ManagerCall::Places) else { panic!("places") };
    let place = places[0].place.clone();
    let give = ManagerCall::Use {
        session,
        names: vec!["poe".into()],
        place: place.clone(),
        clash: OnClash::Ask,
        insert: true,
    };
    let renamed = vec![("poe".to_string(), "poewaves".to_string())];
    assert_eq!(app.asks(give), ManagerReply::Used { clashes: vec![], renamed: renamed.clone(), credited: false });
    assert!(model().to_string().contains("poewaves"), "the one that came is cited");
    // It is found when keys change, but its presentation keeps the old ones, and says so.
    let ask = ManagerCall::CitedIn { session, keys: vec!["poewaves".into()], also: None };
    let ManagerReply::Cited(cited) = app.asks(ask) else { panic!("where") };
    assert_eq!((cited[0].counts.clone(), cited[0].follows), (vec![("poewaves".to_string(), 1)], false));
    let follow = Call::Manager(ManagerCall::FollowKeys { place, renamed });
    assert!(matches!(app.host.call(follow), Reply::Failed(why) if why.contains("keeps the old keys")));
}

#[test]
fn a_notation_of_the_library_is_inserted_in_a_presentation_and_undone_with_its_file() {
    let home = tempfile::tempdir().expect("a folder");
    let app = program(home.path());
    let call = |call: serde_json::Value| {
        let call: Call = serde_json::from_value(call).expect("a call the host knows");
        serde_json::to_value(app.host.call(call)).expect("a reply is JSON")
    };
    let talk = home.path().join("talk");
    call(json!({"type": "CreatePresentation", "value": {"path": talk, "title": "Tides", "theme": "Ocean"}}));
    let slides = call(json!({"type": "Open", "value": {"path": talk, "author": "A"}}))["value"]["session"].clone();
    let model = || call(json!({"type": "SlidesModel", "value": {"session": slides}}))["value"].clone();
    let title = model()["slides"][0]["elements"][0]["id"].clone();
    let caret = json!({"element": title, "part": {"type": "Paragraph", "value": 0}, "offset": 5});
    let selection = json!({"type": "Text", "value": {"from": caret, "to": caret}});
    call(json!({"type": "SlidesSelect", "value": {"session": slides, "selection": selection}}));

    let symbols = home.path().join("symbols.toml");
    let text = "languages = [\"en\"]\n\n[notations.depth]\nsymbol = \"h\"\ndescription = \"Depth\"\n";
    std::fs::write(&symbols, text).expect("written");
    let session = app.opens(Some(&symbols), LibraryKind::Notations);
    let ManagerReply::Places(places) = app.asks(ManagerCall::Places) else { panic!("places") };
    let place = places[0].place.clone();
    let give = ManagerCall::Use {
        session,
        names: vec!["depth".into()],
        place: place.clone(),
        clash: OnClash::Ask,
        insert: true,
    };
    assert_eq!(app.asks(give), ManagerReply::Used { clashes: vec![], renamed: vec![], credited: false });
    let rows = || call(json!({"type": "Notations", "value": {"session": slides}}))["value"]["rows"].clone();
    assert_eq!(rows()[0]["entry"]["name"], "depth");
    assert_eq!(rows()[0]["uses"].as_array().map(Vec::len), Some(1), "it is in the title: {}", rows());
    // The library sees that the presentation uses it.
    let used = app.asks(ManagerCall::UsedIn { kind: LibraryKind::Notations, place });
    assert_eq!(used, ManagerReply::Names(vec!["depth".into()]));
    // One undo takes back the slide and the file.
    call(json!({"type": "SlidesUndo", "value": {"session": slides}}));
    assert_eq!(rows(), json!([]));
    assert!(!model().to_string().contains("depth"), "{}", model());
}

#[test]
fn a_library_has_one_window_whoever_asks() {
    let (here, there) = (tempfile::tempdir().expect("a folder"), tempfile::tempdir().expect("a folder"));
    let (managers, write) = (program(here.path()), program(there.path()));
    let path = library(here.path());
    let (document, folder) = write.opens_document();
    let started = Arc::new(Mutex::new(Vec::new()));
    let show = |hosts: Vec<Host>, from: &Program| {
        let _ = &from.host.set_neighbors(Arc::new(Others { hosts, started: Arc::clone(&started) }));
        let path = Some(path.display().to_string());
        let call = ManagerCall::Show { kind: LibraryKind::Bibliography, path, from: Some(document) };
        assert_eq!(from.host.call(Call::Manager(call)), Reply::Done);
    };
    let (told, shown) = channel();
    managers.host.on_show(move |one| drop(told.send(one.clone())));
    show(vec![managers.host.clone()], &write);
    let asked = shown.try_recv().expect("the window that is there comes to the front");
    assert_eq!((asked.from, asked.path), (Some(folder), Some(decker_session::full_path(&path))));
    assert!(started.lock().expect("free").is_empty(), "no second program is started");

    // Nobody has the windows: the program is started.
    let alone = program(there.path());
    show(vec![], &alone);
    assert_eq!(started.lock().expect("free").len(), 1);
}
