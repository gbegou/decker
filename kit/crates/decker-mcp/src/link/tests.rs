//! The two sides of the link, in one process: an app with a presentation open, and an
//! assistant that comes in by its door.
//!
//! Both sides are the real ones, and so is the socket between them. Only the window is missing: the
//! tests look at what the host pushes to it.

use std::path::Path;
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;
use std::time::Duration;

use decker_host::pipes::Remote;
use decker_host::{Area, Call, Host, Push, Reply};
use decker_session::{AssistantStanding, AssistantState, Event, PersonSaid};
use serde_json::{json, Value};

use super::{door, place, reach};
use crate::consent::Caller;
use crate::outcome::Outcome;

/// An app with a talk open in a window, and an assistant connected to it.
struct Scene {
    /// The host of the app.
    host: Host,
    /// What it pushes to its window.
    pushes: Receiver<Push>,
    /// The connection of the assistant.
    app: Arc<Remote>,
    /// Who the assistant is.
    caller: Caller,
    /// The assistant's side, which keeps the connection.
    _reach: reach::Reach,
    /// The file that says where the app is.
    _note: place::Note,
    /// The folder of it all, removed at the end.
    home: tempfile::TempDir,
}

/// Opens the talk and lets the assistant in.
fn scene() -> Scene {
    let home = tempfile::tempdir().expect("a folder");
    let (push, pushes) = channel();
    let area = Area::at(&home.path().join("open"));
    let host = Host::new(move |one| drop(push.send(one))).with_area(area);
    let path = home.path().join("talk.dks").display().to_string();
    host.call(Call::CreatePresentation {
        path: path.clone(),
        title: "Tides".into(),
        theme: "Sea".into(),
        locale: String::new(),
    });
    assert!(matches!(host.call(Call::Open { path, author: "Ana".into() }), Reply::Opened { .. }));
    let (listener, note, address) = place::listen_in(&home.path().join("run")).expect("listens");
    door::watch(host.clone(), listener, address.clone());
    let mut reach = reach::Reach::default();
    let app = reach.connected(&[address]).pop().expect("connected");
    let caller = Caller { name: "Helper".into(), roots: vec![home.path().to_path_buf()], ..Caller::default() };
    Scene { host, pushes, app, caller, _reach: reach, _note: note, home }
}

impl Scene {
    /// Runs a tool from the assistant's side.
    fn run(&self, tool: &str, arguments: &Value) -> Outcome {
        reach::run(&self.app, tool, arguments, &self.caller, || true).expect("answered")
    }

    /// The next state of the assistant that the window is told and that is as wanted.
    fn told(&self, wanted: impl Fn(&AssistantState) -> bool) -> AssistantState {
        loop {
            let push = self.pushes.recv_timeout(Duration::from_secs(30)).expect("a push");
            if let Event::Assistant(state) = push.event {
                if wanted(&state) {
                    return state;
                }
            }
        }
    }
}

#[test]
fn an_edit_arrives_in_the_window_as_a_step_the_person_can_undo() {
    let scene = scene();
    let canonical = decker_session::full_path(&scene.home.path().join("talk.dks"));
    assert!(reach::has(&scene.app, &canonical));
    assert!(!reach::has(&scene.app, Path::new("/nowhere.dks")));
    assert!(scene.run("list_documents", &json!({})).text.contains("open in a window"));
    let edited = scene.run(
        "edit_presentation",
        &json!({"document": "talk.dks", "label": "Add a slide", "edits": [{"op": "add_slide"}]}),
    );
    assert!(!edited.refused, "{}", edited.text);
    let state = scene.told(|state| state.standing == AssistantStanding::Idle);
    assert_eq!((state.name.as_str(), state.last.as_str()), ("Helper", "Add a slide"));
    let session = scene.host.opened_places().first().expect("open").session;
    let slides = |host: &Host| {
        let read = |open: &mut decker_session::OpenPresentation| {
            ((open.presentation().slides().len(), open.undo_name().map(String::from)), false)
        };
        host.on_presentation(session, read).expect("open")
    };
    assert_eq!(slides(&scene.host), (2, Some("Helper: Add a slide".into())));
    scene.host.call(Call::SlidesUndo { session });
    assert_eq!(slides(&scene.host).0, 1);
    // The document belongs to the window.
    assert!(scene.run("close_document", &json!({"document": "talk.dks"})).refused);
}

#[test]
fn the_window_is_asked_and_can_stop_the_assistant() {
    let scene = scene();
    let export = json!({"document": "talk.dks", "format": "powerpoint", "to": "talk.pptx"});
    let outcome = std::thread::scope(|threads| {
        let ran = threads.spawn(|| reach::run(&scene.app, "export", &export, &scene.caller, || true));
        let state = scene.told(|state| state.question.is_some());
        let question = state.question.expect("asked");
        assert!(question.sentence.contains("talk.pptx"));
        scene.host.call(Call::AnswerAssistant { id: state.id, question: question.number, said: PersonSaid::Once });
        ran.join().expect("ran").expect("answered")
    });
    assert!(!outcome.refused, "{}", outcome.text);
    assert!(scene.home.path().join("talk.pptx").is_file());

    // A call given up while the question is open takes the question away.
    assert_eq!(reach::run(&scene.app, "export", &export, &scene.caller, || false), None);
    scene.told(|state| state.question.is_none() && state.standing == AssistantStanding::Idle);

    let id = scene.told_id();
    scene.host.call(Call::StopAssistant { id: id.clone(), stop: true });
    let refused = scene.run("outline", &json!({"document": "talk.dks"}));
    assert!(refused.refused && refused.text.contains("stopped"), "{}", refused.text);
    scene.host.call(Call::StopAssistant { id, stop: false });
    assert!(!scene.run("outline", &json!({"document": "talk.dks"})).refused);
}

impl Scene {
    /// The id of the assistant, from the news of a call it makes.
    fn told_id(&self) -> String {
        self.run("outline", &json!({"document": "talk.dks"}));
        self.told(|_| true).id
    }
}

#[test]
fn without_the_word_nobody_comes_in() {
    let scene = scene();
    let (listener, _note, address) = place::listen_in(&scene.home.path().join("run")).expect("listens");
    door::watch(scene.host.clone(), listener, address.clone());
    let wrong = place::Address { token: "guess".into(), ..address };
    let mut reach = reach::Reach::default();
    let app = reach.connected(&[wrong]).pop().expect("the socket is there");
    let outcome = reach::run(&app, "list_documents", &json!({}), &scene.caller, || true).expect("ended");
    assert!(outcome.refused && !outcome.text.contains("talk"), "{}", outcome.text);
}

#[cfg(unix)]
#[test]
fn the_folder_is_for_the_person_alone() {
    use std::os::unix::fs::PermissionsExt;
    let home = tempfile::tempdir().expect("a folder");
    let run = home.path().join("run");
    std::fs::create_dir(&run).expect("made");
    std::fs::set_permissions(&run, std::fs::Permissions::from_mode(0o755)).expect("opened up");
    let (_listener, note, _) = place::listen_in(&run).expect("listens");
    assert_eq!(std::fs::metadata(&run).expect("there").permissions().mode() & 0o777, 0o700);
    drop(note);
    let left = std::fs::read_dir(&run).expect("read").flatten();
    assert!(left.map(|entry| entry.path()).all(|path| path.extension().is_none_or(|end| end != "json")));
}
