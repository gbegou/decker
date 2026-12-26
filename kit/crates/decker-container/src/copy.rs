//! Save as, from a folder to a folder: a copy of the folder of a document.

use std::path::Path;

use crate::error::ContainerError;
use crate::full_path::{existing_path, future_path};
use crate::listing::{listing_with, CopiedText};

/// Makes the folder a new file goes in, when it is not there yet.
///
/// # Errors
///
/// [`ContainerError::Io`] about the file, not about its folder: the file is what the person
/// chose, and the name they know. A file that stands where the folder should be is said as a
/// folder that is not there; "already there" would seem to be about the new file.
pub fn make_folder_of(file: &Path) -> Result<(), ContainerError> {
    let Some(folder) = file.parent().filter(|folder| !folder.as_os_str().is_empty()) else { return Ok(()) };
    std::fs::create_dir_all(folder).map_err(|error| {
        let taken = error.kind() == std::io::ErrorKind::AlreadyExists;
        ContainerError::io(file, if taken { std::io::ErrorKind::NotFound.into() } else { error })
    })
}

/// Copies the folder of a document, with everything a file would carry (the versions
/// included; see `zipped.rs` for what stays out), to a place that does not exist yet or is
/// an empty folder. Used by "Save as" when the copy is a folder; when it is a file, the
/// folder is packed instead. `texts` are those of the person, put in the place of those on the
/// disk.
///
/// # Errors
///
/// [`ContainerError::Taken`] when the place holds something, [`ContainerError::Inside`]
/// when it is inside the folder copied, [`ContainerError::Io`] when a file cannot be read
/// or written (what was copied so far is then removed).
pub fn copy_folder(from: &Path, to: &Path, texts: &[CopiedText]) -> Result<(), ContainerError> {
    // The place is not there yet, and either path may be written another way: through a link, or relative.
    let inside = existing_path(from).ok().zip(future_path(to)).is_some_and(|(from, to)| to.starts_with(from));
    if inside || to.starts_with(from) {
        return Err(ContainerError::Inside { path: to.display().to_string() });
    }
    let held = std::fs::read_dir(to).map(|mut entries| entries.next().is_some()).unwrap_or(false);
    if held || to.is_file() {
        return Err(ContainerError::Taken { path: to.display().to_string() });
    }
    let existed = to.exists();
    let copied = copy_all(from, to, texts);
    if copied.is_err() && !existed {
        let _ = std::fs::remove_dir_all(to);
    }
    copied
}

/// Does the work of [`copy_folder`].
fn copy_all(from: &Path, to: &Path, texts: &[CopiedText]) -> Result<(), ContainerError> {
    std::fs::create_dir_all(to).map_err(|source| ContainerError::io(to, source))?;
    for entry in listing_with(from, texts)? {
        let target = to.join(&entry.name);
        let done = if entry.is_dir {
            std::fs::create_dir_all(&target)
        } else if let Some(text) = &entry.text {
            std::fs::write(&target, text)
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
        std::fs::write(from.join(".document.md.recovery.held"), "{}").expect("what goes with it");
        std::fs::write(from.join("figures").join("x.svg"), "<svg/>").expect("a picture");
        std::fs::write(from.join(".git/HEAD"), "ref: refs/heads/main\n").expect("history");
        copy_folder(&from, &to, &[]).expect("copied");
        assert!(to.join("figures").join("x.svg").is_file());
        assert!(to.join(".git/HEAD").is_file(), "the versions travel");
        assert!(!to.join(".document.md.recovery").exists(), "the recovery copy does not");
        assert!(!to.join(".document.md.recovery.held").exists(), "nor what goes with it");
        // The place is taken now, and a folder is not copied into itself.
        assert!(matches!(copy_folder(&from, &to, &[]), Err(ContainerError::Taken { .. })));
        assert!(matches!(copy_folder(&from, &from.join("inside"), &[]), Err(ContainerError::Inside { .. })));
    }

    #[test]
    fn the_text_of_the_person_takes_the_place_of_the_one_on_the_disk_which_stays() {
        let place = tempfile::tempdir().expect("a folder to write in");
        let (from, to) = (place.path().join("a"), place.path().join("b"));
        std::fs::create_dir_all(&from).expect("folder");
        std::fs::write(from.join("chapter.md"), "Saved.\n").expect("the text");
        std::fs::write(from.join("refs.bib"), "@book{a}\n").expect("the entries");
        let main = [CopiedText {
            read_from: "chapter.md".to_string(),
            name: "document.md".to_string(),
            text: Some("Not saved.\n".to_string()),
        }];
        copy_folder(&from, &to, &main).expect("copied");
        let read = |path: std::path::PathBuf| std::fs::read_to_string(path).expect("read");
        assert_eq!(read(to.join("document.md")), "Not saved.\n");
        assert!(!to.join("chapter.md").exists(), "the text is not there twice");
        assert!(to.join("refs.bib").is_file());
        assert_eq!(read(from.join("chapter.md")), "Saved.\n");
        // And the same as a file.
        let file = place.path().join("b.dkw");
        crate::pack_with(&from, &file, crate::Kind::Document, &main).expect("packed");
        crate::unpack(&file, &place.path().join("c")).expect("unpacked");
        assert_eq!(read(place.path().join("c/document.md")), "Not saved.\n");
        assert!(!place.path().join("c/chapter.md").exists());
    }

    #[test]
    fn chapters_go_with_the_text_and_those_that_are_no_more_stay_behind() {
        let place = tempfile::tempdir().expect("a folder to write in");
        let from = place.path().join("a");
        std::fs::create_dir_all(from.join("old")).expect("folder");
        std::fs::write(from.join("document.md"), "Saved.\n").expect("the text");
        std::fs::write(from.join("old/tank.md"), "# Tank\n").expect("a chapter");
        std::fs::write(from.join("chapters.txt"), "Notes.\n").expect("a file");
        let main = "::: {.chapter file=\"chapters/tank.md\"}\n:::\n";
        let text = |name: &str, text: Option<&str>| CopiedText {
            read_from: name.to_string(),
            name: name.to_string(),
            text: text.map(str::to_string),
        };
        let texts =
            [text("document.md", Some(main)), text("chapters/tank.md", Some("# Tank\n")), text("old/tank.md", None)];
        let (to, file) = (place.path().join("b"), place.path().join("b.dkw"));
        copy_folder(&from, &to, &texts).expect("copied");
        assert_eq!(std::fs::read_to_string(to.join("chapters/tank.md")).expect("read"), "# Tank\n");
        assert!(!to.join("old").exists() && from.join("old/tank.md").exists());
        // Packed with these texts, or from the copy that has them: the same bytes.
        crate::pack_with(&from, &file, crate::Kind::Document, &texts).expect("packed");
        let again = place.path().join("again.dkw");
        crate::pack(&to, &again, crate::Kind::Document).expect("packed");
        assert_eq!(std::fs::read(&file).expect("read"), std::fs::read(&again).expect("read"));
    }
}
