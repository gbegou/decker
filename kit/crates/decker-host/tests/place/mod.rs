//! What the tests of files share: a place in a temporary folder, and calls made in JSON as a
//! window makes them.
#![allow(dead_code)] // each file of tests uses a part of it

use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver};
use std::time::Duration;

use decker_host::{Area, Call, Host, Push};
use serde_json::{json, Value};

/// A place for files and for the working folders, in a temporary folder.
pub struct Place {
    /// The temporary folder.
    home: tempfile::TempDir,
}

impl Place {
    /// A new place.
    pub fn new() -> Place {
        Place { home: tempfile::tempdir().expect("a folder to write in") }
    }

    /// A path in the place: the names have spaces and French letters, as the owner's files do.
    /// It is written in full, as decker says it: the temporary folder of Windows may be named in
    /// a short form (`RUNNER~1`).
    pub fn path(&self, name: &str) -> PathBuf {
        decker_session::full_path(self.home.path()).join(name)
    }

    /// The working folders kept for open files.
    pub fn area(&self) -> Area {
        Area::at(&self.home.path().join("travail"))
    }

    /// How many working folders there are.
    pub fn working_folders(&self) -> usize {
        std::fs::read_dir(self.area().root()).map(|entries| entries.count()).unwrap_or(0)
    }

    /// A host that keeps its working folders here, with the pushes it makes.
    pub fn host(&self) -> (Host, Receiver<Value>) {
        let (pushes, received) = channel();
        let host = Host::new(move |push: Push| {
            let _ = pushes.send(serde_json::to_value(push).expect("a push is JSON"));
        });
        host.set_macro_settings(settings_away());
        (host.with_area(self.area()), received)
    }
}

thread_local! {
    /// The folder of [`away`]: each test has a thread of its own, and the folder goes with it.
    static AWAY: tempfile::TempDir = tempfile::tempdir().expect("a folder to write in");
}

/// A place for the working folders and the unsaved work of the test that asks, so that nothing is
/// left among the person's.
pub fn away() -> Area {
    AWAY.with(|home| Area::at(&home.path().join("open")))
}

/// The settings of a person who is nobody, beside them.
pub fn settings_away() -> decker_session::Settings {
    AWAY.with(|home| decker_session::Settings::at(Some(home.path().join("settings"))))
}

/// Makes a call given as JSON and gives the reply as JSON.
pub fn call(host: &Host, call: Value) -> Value {
    let call: Call = serde_json::from_value(call).expect("a call the host knows");
    serde_json::to_value(host.call(call)).expect("a reply is JSON")
}

/// Waits for the next push of a kind of event.
pub fn next(received: &Receiver<Value>, kind: &str) -> Value {
    loop {
        let push = received.recv_timeout(Duration::from_secs(60)).expect("the session pushes");
        if push["event"]["type"] == kind {
            return push["event"]["value"].clone();
        }
    }
}

/// Opens a path, and gives the number of the session.
pub fn open(host: &Host, path: &Path) -> u64 {
    let opened = call(host, json!({"type": "Open", "value": {"path": path, "author": "Ana"}}));
    assert_eq!(opened["type"], "Opened", "{opened}");
    opened["value"]["session"].as_u64().expect("a number")
}

/// Sets the text of an open document as source, and saves.
pub fn write(host: &Host, session: u64, text: &str) -> Value {
    call(host, json!({"type": "SetSource", "value": {"session": session, "text": text}}));
    call(host, json!({"type": "Save", "value": {"session": session}}))
}

/// The source of an open document.
pub fn source(host: &Host, session: u64) -> String {
    call(host, json!({"type": "Source", "value": {"session": session}}))["value"].as_str().expect("text").to_string()
}

/// Closes a session.
pub fn close(host: &Host, session: u64) {
    assert_eq!(call(host, json!({"type": "Close", "value": {"session": session}})), json!({"type": "Done"}));
}

/// Makes a new document file, with a title.
pub fn create(host: &Host, path: &Path) {
    let made = call(host, json!({"type": "Create", "value": {"path": path, "title": "Mémoire"}}));
    assert_eq!(made, json!({"type": "Done"}));
}
