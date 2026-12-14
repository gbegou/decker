//! Save as: a copy of the folder of a document, kept as a new document.

use std::fs;
use std::path::Path;

/// Copies a folder and what is in it to a place that does not exist yet, or is an empty
/// folder. The folder `.git` is left out: the copy is a new document, with no versions
/// yet, and the recovery files of the first are not carried over either.
///
/// # Errors
///
/// A sentence for the person when the place is taken, or a file cannot be read or
/// written.
pub(crate) fn folder(from: &Path, to: &Path) -> Result<(), String> {
    if to.starts_with(from) {
        return Err("A document cannot be saved inside itself.".to_string());
    }
    let taken = fs::read_dir(to).map(|mut entries| entries.next().is_some()).unwrap_or(false);
    if taken || to.is_file() {
        return Err(format!("{}: there is already something here.", to.display()));
    }
    copy_inside(from, to).map_err(|error| format!("{}: {error}", to.display()))
}

/// Whether a file name is that of a recovery copy (`.document.md.recovery`).
fn is_recovery(name: &str) -> bool {
    name.starts_with('.') && name.ends_with(".recovery")
}

/// Copies what is in a folder into another, which is made if it is not there.
fn copy_inside(from: &Path, to: &Path) -> std::io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let name = entry.file_name();
        if name == ".git" || is_recovery(&name.to_string_lossy()) {
            continue;
        }
        let target = to.join(&name);
        if entry.file_type()?.is_dir() {
            copy_inside(&entry.path(), &target)?;
        } else {
            fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_is_copied_without_its_history_and_never_over_something() {
        let place = tempfile::tempdir().expect("a folder to write in");
        let (from, to) = (place.path().join("a"), place.path().join("b"));
        fs::create_dir_all(from.join("figures")).expect("folders");
        fs::create_dir_all(from.join(".git")).expect("history");
        fs::write(from.join("document.md"), "# One\n").expect("the document");
        fs::write(from.join("figures").join("x.svg"), "<svg/>").expect("a picture");
        folder(&from, &to).expect("copied");
        assert!(to.join("figures").join("x.svg").is_file());
        assert!(!to.join(".git").exists());
        // The place is taken now, and a folder is not copied into itself.
        assert!(folder(&from, &to).is_err());
        assert!(folder(&from, &from.join("inside")).is_err());
    }
}
