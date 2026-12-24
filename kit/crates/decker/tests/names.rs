//! What `decker-mode` knows by itself, having nothing to load, is what the crates that own it say.

use std::path::Path;

use decker_mode::App;

#[test]
fn the_files_of_a_folder_have_the_names_of_the_crates_that_own_them() {
    assert_eq!(decker_mode::DOCUMENT_FILE, decker_session::DOCUMENT_FILE);
    assert_eq!(decker_mode::PRESENTATION_FILE, decker_slides::format::FILE_NAME);
}

#[test]
fn every_kind_of_file_of_decker_opens_in_an_app() {
    let kinds = [
        (decker_container::DOCUMENT_EXTENSION, App::Write),
        (decker_container::PRESENTATION_EXTENSION, App::Stage),
        (decker_container::LAYOUTS_EXTENSION, App::Stage),
    ];
    for (ending, app) in kinds {
        assert_eq!(App::of_path(Path::new(&format!("file.{ending}"))), Some(app), ".{ending}");
    }
}

/// Without the windows, an app says why it does not open; the commands work as they do with them.
#[cfg(not(feature = "apps"))]
#[test]
fn without_the_windows_an_app_says_why_it_does_not_open() {
    let decker = |word: &str| std::process::Command::new(env!("CARGO_BIN_EXE_decker")).arg(word).output().unwrap();
    let app = decker("write");
    assert!(!app.status.success());
    assert!(String::from_utf8_lossy(&app.stderr).contains("Could not open decker Write"));
    // These two start decker Library: they must not end well when it cannot open.
    for word in ["bibliography", "notations"] {
        let library = decker(word);
        assert!(!library.status.success(), "{word}");
        assert!(String::from_utf8_lossy(&library.stderr).contains("Could not open decker Library"), "{word}");
    }
    assert!(decker("--version").status.success());
}

/// Without a display (over ssh), or with one that does not answer, an app and the commands that
/// start one say so in a sentence and fail.
#[cfg(all(feature = "apps", target_os = "linux"))]
#[test]
fn without_a_display_an_app_says_so() {
    let settings = tempfile::tempdir().unwrap();
    let decker = |word: &str, display: &str| {
        let mut command = std::process::Command::new(env!("CARGO_BIN_EXE_decker"));
        command.arg(word).env("DECKER_SETTINGS_FOLDER", settings.path()).env("DECKER_DRIVEN", "1");
        for name in ["WAYLAND_DISPLAY", "GDK_BACKEND", "XDG_RUNTIME_DIR"] {
            command.env_remove(name);
        }
        let ended = command.env("DISPLAY", display).output().unwrap();
        (ended.status.code(), String::from_utf8_lossy(&ended.stderr).into_owned())
    };
    for (word, app) in [("write", "Write"), ("stage", "Stage"), ("talk", "Talk"), ("bibliography", "Library")] {
        // The second net: no display has this number, and the library of the windows panics.
        for display in ["", ":65000"] {
            let (code, said) = decker(word, display);
            assert_eq!(code, Some(1), "{word} on '{display}': {said}");
            assert!(said.contains(&format!("Could not start decker {app}: no display was found.")), "{said}");
            assert!(!said.contains("panicked"), "{word} on '{display}': {said}");
        }
    }
}
