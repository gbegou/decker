//! Save as, from a folder to a folder: a copy of the folder of a document.

use std::path::Path;

use crate::error::ContainerError;
use crate::zipped::listing;

/// Copies the folder of a document, with everything a file would carry (the versions
/// included; see `zipped.rs` for what stays out), to a place that does not exist yet or is
/// an empty folder. Used by "Save as" when the copy is a folder; when it is a file, the
/// folder is packed instead.
///
/// # Errors
///
/// [`ContainerError::Taken`] when the place holds something, [`ContainerError::Inside`]
/// when it is inside the folder copied, [`ContainerError::Io`] when a file cannot be read
/// or written (what was copied so far is then removed).
pub fn copy_folder(from: &Path, to: &Path) -> Result<(), ContainerError> {
    let (full_from, full_to) = (from.canonicalize(), to.canonicalize());
    if matches!((&full_from, &full_to), (Ok(from), Ok(to)) if to.starts_with(from)) || to.starts_with(from) {
        return Err(ContainerError::Inside { path: to.display().to_string() });
    }
    let held = std::fs::read_dir(to).map(|mut entries| entries.next().is_some()).unwrap_or(false);
    if held || to.is_file() {
        return Err(ContainerError::Taken { path: to.display().to_string() });
    }
    let existed = to.exists();
    let copied = copy_all(from, to);
    if copied.is_err() && !existed {
        let _ = std::fs::remove_dir_all(to);
    }
    copied
}

/// Does the work of [`copy_folder`].
fn copy_all(from: &Path, to: &Path) -> Result<(), ContainerError> {
    std::fs::create_dir_all(to).map_err(|source| ContainerError::io(to, source))?;
    for entry in listing(from)? {
        let target = to.join(&entry.name);
        let done = if entry.is_dir {
            std::fs::create_dir_all(&target)
        } else {
            std::fs::copy(&entry.path, &target).map(|_| ())
        };
        done.map_err(|source| ContainerError::io(&target, source))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_is_copied_with_its_history_and_never_over_something() {
        let place = tempfile::tempdir().expect("a folder to write in");
        let (from, to) = (place.path().join("a"), place.path().join("b"));
        std::fs::create_dir_all(from.join("figures")).expect("folders");
        std::fs::create_dir_all(from.join(".git")).expect("history");
        std::fs::write(from.join("document.md"), "# One\n").expect("the document");
        std::fs::write(from.join(".document.md.recovery"), "unsaved").expect("recovery");
        std::fs::write(from.join("figures").join("x.svg"), "<svg/>").expect("a picture");
        std::fs::write(from.join(".git/HEAD"), "ref: refs/heads/main\n").expect("history");
        copy_folder(&from, &to).expect("copied");
        assert!(to.join("figures").join("x.svg").is_file());
        assert!(to.join(".git/HEAD").is_file(), "the versions travel");
        assert!(!to.join(".document.md.recovery").exists(), "the recovery copy does not");
        // The place is taken now, and a folder is not copied into itself.
        assert!(matches!(copy_folder(&from, &to), Err(ContainerError::Taken { .. })));
        assert!(matches!(copy_folder(&from, &from.join("inside")), Err(ContainerError::Inside { .. })));
    }
}
