//! The program ended by force in the middle of the work, and started again: what was typed is offered
//! to the right document, on this computer only. The real program, because what is tested is what the
//! system does with its files and its locks when it dies; on each system, because they do it differently.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde_json::{json, Value};

mod client;
use client::Host;

/// The longest wait for the copies that are written aside every 15 seconds.
const PATIENCE: Duration = Duration::from_secs(90);

/// A document with chapters in files of their own.
const THESIS: [(&str, &str); 3] = [
    (
        "document.md",
        "::: {.chapter file=\"chapters/tank.md\"}\n:::\n\n::: {.chapter file=\"chapters/tides.md\"}\n:::\n",
    ),
    ("chapters/tank.md", "+++\nmain = \"../document.md\"\n+++\n\n# Tank\n\nDeep.\n"),
    ("chapters/tides.md", "+++\nmain = \"../document.md\"\n+++\n\n# Tides\n\nSlow.\n"),
];

/// Writes a folder with these files, under a name with a space and an accent.
fn folder(home: &Path, name: &str, files: &[(&str, &str)]) -> PathBuf {
    let folder = home.join(name);
    for (file, text) in files {
        let path = folder.join(file);
        std::fs::create_dir_all(path.parent().expect("a folder")).expect("made");
        std::fs::write(path, text).expect("written");
    }
    folder
}

/// Opens a path: the session, and whether unsaved work is offered.
fn open(host: &mut Host, path: &Path) -> (u64, bool) {
    let opened = host.call(&json!({"type": "Open", "value": {"path": path, "author": "Ana"}}));
    assert_eq!(opened["type"], "Opened", "{}: {opened}", path.display());
    (opened["value"]["session"].as_u64().expect("a number"), opened["value"]["recovery"] == true)
}

/// Makes a call about a session.
fn ask(host: &mut Host, session: u64, call: &str) -> Value {
    host.call(&json!({"type": call, "value": {"session": session}}))
}

/// The whole text that is open.
fn source(host: &mut Host, session: u64) -> String {
    ask(host, session, "Source")["value"].as_str().expect("a text").to_string()
}

/// Puts a word in the place of another in the open text, without saving.
fn change(host: &mut Host, session: u64, from: &str, to: &str) {
    let text = source(host, session);
    assert!(text.contains(from), "no {from} in {text}");
    let set = json!({"type": "SetSource", "value": {"session": session, "text": text.replacen(from, to, 1)}});
    let reply = host.call(&set);
    assert_ne!(reply["type"], "Failed", "{reply}");
}

/// Takes the work that is offered.
fn take(host: &mut Host, session: u64) {
    let taken = host.call(&json!({"type": "Recover", "value": {"session": session, "take": true}}));
    assert_ne!(taken["type"], "Failed", "{taken}");
}

/// How many recovery copies there are under a folder.
fn copies(folder: &Path) -> usize {
    let entries = std::fs::read_dir(folder).into_iter().flatten().flatten().map(|entry| entry.path());
    entries
        .map(
            |path| {
                if path.is_dir() {
                    copies(&path)
                } else {
                    usize::from(path.to_string_lossy().ends_with(".recovery"))
                }
            },
        )
        .sum()
}

/// Copies a folder, as a program that synchronizes two computers does.
fn synchronize(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).expect("made");
    for entry in std::fs::read_dir(from).expect("listed").flatten() {
        let target = to.join(entry.file_name());
        if entry.path().is_dir() {
            synchronize(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), target).expect("copied");
        }
    }
}

#[test]
fn work_typed_before_the_program_was_killed_is_offered_to_its_document_on_this_computer() {
    let home = tempfile::tempdir().expect("a folder to write in");
    let (here, there) = (home.path().join("here"), home.path().join("there"));
    let words = |word: &str| format!("# {word}\n\nDeep water.\n");
    let paper = folder(home.path(), "Mon mémoire", &[("document.md", &words("Paper"))]);
    let moved = folder(home.path(), "Before", &[("document.md", &words("Moved"))]);
    let thesis = folder(home.path(), "Thèse", &THESIS);
    let packed = home.path().join("Été.dkw");
    let inside = folder(home.path(), "inside", &[("document.md", &words("Packed"))]);
    decker_container::pack(&inside, &packed, decker_container::Kind::Document).expect("packed");

    // All at once in one program: the wait for the copies is long.
    let mut host = Host::start_on(&here);
    for path in [&paper, &moved, &packed] {
        let (session, offered) = open(&mut host, path);
        assert!(!offered);
        change(&mut host, session, "Deep water", "Shallow water");
    }
    let (session, _) = open(&mut host, &thesis);
    change(&mut host, session, "Slow.", "Fast.");
    let started = Instant::now();
    while copies(&here) < 4 {
        assert!(started.elapsed() < PATIENCE, "{} copies", copies(&here));
        std::thread::sleep(Duration::from_millis(100));
    }
    host.kill();
    assert_eq!(copies(&paper) + copies(&moved) + copies(&thesis), 0, "the work is not in the folders");
    assert_eq!(std::fs::read_to_string(paper.join("document.md")).expect("read"), words("Paper"));

    // Another computer, whose folder is kept the same as this one, hears nothing of that work.
    let theirs = home.path().join("their computer/Mon mémoire");
    synchronize(&paper, &theirs);
    let mut other = Host::start_on(&there);
    assert!(!open(&mut other, &theirs).1);
    assert!(other.finish());

    let renamed = home.path().join("After");
    std::fs::rename(&moved, &renamed).expect("renamed");
    let mut host = Host::start_on(&here);
    for path in [&paper, &renamed, &packed, &thesis] {
        let (session, offered) = open(&mut host, path);
        assert!(offered, "{}", path.display());
        take(&mut host, session);
        let word = if *path == thesis { "Fast." } else { "Shallow water" };
        assert!(source(&mut host, session).contains(word), "{}", path.display());
        assert_eq!(ask(&mut host, session, "Save"), json!({"type": "Done"}));
        assert_eq!(ask(&mut host, session, "Close"), json!({"type": "Done"}));
        let (session, offered) = open(&mut host, path);
        assert!(!offered, "{}: what was saved is not offered again", path.display());
        assert!(source(&mut host, session).contains(word), "{}", path.display());
    }
    assert!(std::fs::read_to_string(thesis.join("chapters/tides.md")).expect("read").contains("Fast."));
    assert!(host.finish());
}

#[test]
fn unsaved_work_is_kept_though_nobody_reads_what_the_program_says() {
    let home = tempfile::tempdir().expect("a folder to write in");
    let here = home.path().join("here");
    let text = format!("# Water\n\n{}", "Deep water is slow, and a pipe holds little.\n\n".repeat(400));
    let paper = folder(home.path(), "Paper", &[("document.md", &text)]);
    let mut host = Host::start_on(&here);
    let (session, _) = open(&mut host, &paper);
    // Every change moves all the pages, which the program sends: many times what a pipe holds.
    for round in 1..=3 {
        let moved = text.replacen("Water\n\n", &format!("Water\n\n{}", "Shallow water.\n\n".repeat(round)), 1);
        let set = json!({"type": "SetSource", "value": {"session": session, "text": moved}});
        host.write(&json!({"id": 1000 + round, "call": set}).to_string());
        std::thread::sleep(Duration::from_millis(500));
    }
    let started = Instant::now();
    while copies(&here) == 0 {
        assert!(started.elapsed() < PATIENCE, "no copy");
        std::thread::sleep(Duration::from_millis(100));
    }
    host.kill();
    let mut host = Host::start_on(&here);
    let (session, offered) = open(&mut host, &paper);
    assert!(offered);
    take(&mut host, session);
    assert!(source(&mut host, session).contains("Shallow water."));

    // The script ends its side and still holds the output, which nobody reads: the program ends all the same,
    // and what came last is kept.
    for round in 1..=3 {
        let moved = text.replacen("Water\n\n", &format!("Water\n\n{}", "Still water.\n\n".repeat(round)), 1);
        let set = json!({"type": "SetSource", "value": {"session": session, "text": moved}});
        host.write(&json!({"id": 2000 + round, "call": set}).to_string());
        std::thread::sleep(Duration::from_millis(500));
    }
    let (took, well) = host.forget();
    assert!(well && took < PATIENCE, "{took:?}");
    let mut host = Host::start_on(&here);
    let (session, offered) = open(&mut host, &paper);
    assert!(offered);
    take(&mut host, session);
    assert_eq!(source(&mut host, session).matches("Still water.").count(), 3);
    assert!(host.finish());
}

/// Why a path is not opened.
fn refused(host: &mut Host, path: &Path) -> String {
    let reply = host.call(&json!({"type": "Open", "value": {"path": path, "author": "Ana"}}));
    assert_eq!(reply["type"], "Failed", "{}: {reply}", path.display());
    reply["value"].as_str().expect("a sentence").to_string()
}

#[test]
fn a_folder_has_one_window_on_a_computer_and_is_free_at_once_when_its_program_is_killed() {
    let home = tempfile::tempdir().expect("a folder to write in");
    let (here, there) = (home.path().join("here"), home.path().join("there"));
    let paper = folder(home.path(), "Mon mémoire", &[("document.md", "# Paper\n\nDeep water.\n")]);
    let mut first = Host::start_on(&here);
    let (session, _) = open(&mut first, &paper);
    change(&mut first, session, "Deep water", "Shallow water");
    let started = Instant::now();
    while copies(&here) == 0 {
        assert!(started.elapsed() < PATIENCE, "no copy");
        std::thread::sleep(Duration::from_millis(100));
    }

    // Another program of this computer is told so, and does not see the unsaved work as that of a crash.
    let mut second = Host::start_on(&here);
    let why = refused(&mut second, &paper);
    assert!(why.contains("Mon mémoire is already open in another decker window"), "{why}");
    assert_eq!(copies(&here), 1);

    // Nothing of the lock is in the folder, for a synchronizer to carry: a copy of it on another computer is
    // free, and so is the folder itself on a disk that two computers share.
    let names: Vec<_> = std::fs::read_dir(&paper).expect("listed").flatten().map(|entry| entry.file_name()).collect();
    assert_eq!(names, ["document.md"]);
    let theirs = home.path().join("their computer/Mon mémoire");
    synchronize(&paper, &theirs);
    let mut other = Host::start_on(&there);
    for path in [&theirs, &paper] {
        let (session, offered) = open(&mut other, path);
        assert!(!offered);
        assert_eq!(ask(&mut other, session, "Close"), json!({"type": "Done"}));
    }
    assert!(other.finish());

    // No old lock is left by a program that did not end by itself.
    first.kill();
    let (session, offered) = open(&mut second, &paper);
    assert!(offered);
    take(&mut second, session);
    assert!(source(&mut second, session).contains("Shallow water"));
    assert!(second.finish());
}

/// How often the program is killed while it saves.
const ROUNDS: u64 = 12;

#[test]
fn a_program_killed_while_it_saves_leaves_the_save_before_or_this_one_and_never_less() {
    let home = tempfile::tempdir().expect("a folder to write in");
    let here = home.path().join("here");
    let thesis = folder(home.path(), "Thèse", &THESIS);
    let packed = home.path().join("Été.dkw");
    decker_container::pack(&thesis, &packed, decker_container::Kind::Document).expect("packed");
    for path in [&thesis, &packed] {
        // The number the last save that was answered wrote in both chapters.
        let mut done = 0;
        let (mut from, mut slow) = ("Deep.".to_string(), "Slow.".to_string());
        for round in 0..ROUNDS {
            let mut host = Host::start_on(&here);
            let (session, offered) = open(&mut host, path);
            if offered {
                take(&mut host, session);
            }
            let text = source(&mut host, session);
            if round > 0 {
                let found: Vec<u64> =
                    text.lines().filter_map(|line| line.strip_prefix("Save ")?.parse().ok()).collect();
                assert_eq!(found.len(), 2, "{}: {text}", path.display());
                assert!(found[0] == found[1] && found[0] >= done, "{}: {found:?} after {done}", path.display());
                (from, slow) = (format!("Save {}", found[0]), format!("Save {}", found[1]));
                done = found[0];
            }
            let next = done + 1;
            change(&mut host, session, &from, &format!("Save {next}"));
            change(&mut host, session, &slow, &format!("Save {next}"));
            // Each round is stopped at another moment of a save.
            if round % 4 == 0 {
                assert_eq!(ask(&mut host, session, "Save"), json!({"type": "Done"}));
                done = next;
            } else {
                host.write(&json!({"id": 9999, "call": {"type": "Save", "value": {"session": session}}}).to_string());
                std::thread::sleep(Duration::from_micros(700 * round * round));
            }
            host.kill();
        }
    }
}
