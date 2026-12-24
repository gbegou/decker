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
