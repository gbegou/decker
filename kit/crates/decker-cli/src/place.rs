//! A document or presentation named at the command line: a folder, or a `.dkw` or `.dks` file.
//!
//! The commands that only read a document (`typeset`, `check`, `export`) open it as the
//! apps do, with a session, which works on a folder. A file is unpacked into a private copy
//! for that, which leaves nothing behind and does not stop the file from being open in an
//! app at the same time. This module is the one place that knows the difference; the
//! commands ask it for the folder and for the names to give what they write.

use std::path::{Path, PathBuf};

use decker_container::{Area, ContainerError, Home, Working};
use decker_doc::Diagnostic;
use decker_session::OpenDocument;

use crate::report;

/// A document or presentation named by the person, ready to be read.
pub struct Named {
    /// What the sessions open: the folder, or the private copy of a file.
    folder: PathBuf,
    /// The file when it is one.
    file: Option<PathBuf>,
    /// The private copy of a file; removed when this goes.
    _copy: Option<Working>,
}

impl Named {
    /// Reads what a path names: a file is unpacked to a private copy.
    ///
    /// # Errors
    ///
    /// A message for the terminal when the file cannot be unpacked (it is not a decker
    /// file, or is damaged).
    pub fn of(path: &Path) -> Result<Named, String> {
        match Home::of(path) {
            Home::Folder(folder) => Ok(Named { folder, file: None, _copy: None }),
            Home::File { path, .. } => {
                let copy = Working::view(&Area::standard(), &path).map_err(|error| match error {
                    ContainerError::Damaged { .. } => {
                        format!("{error} `decker recover` takes out what can still be read.")
                    }
                    other => other.to_string(),
                })?;
                let full =
                    decker_session::existing_path(&path).map_err(|error| decker_disk::not_opened(path, &error))?;
                Ok(Named { folder: copy.folder().to_path_buf(), file: Some(full), _copy: Some(copy) })
            }
        }
    }

    /// The folder to open: the sessions read it as they read any folder.
    pub fn folder(&self) -> &Path {
        &self.folder
    }

    /// Opens the document as an app does, whole: when the path is that of the file of a chapter, gives
    /// this file too, as the document names it.
    ///
    /// # Errors
    ///
    /// A message for the terminal when it cannot be read.
    pub fn open(&self) -> Result<(OpenDocument, Option<String>), String> {
        // The recovery copy, if any, is not used here: the commands work on what is saved.
        let (open, _) = OpenDocument::open(&self.folder, "").map_err(|error| error.to_string())?;
        let Some(chapter) = open.chapter_alone().map(str::to_string) else { return Ok((open, None)) };
        Ok((open.whole().map_err(|error| error.to_string())?, Some(chapter)))
    }

    /// The file, when the document is one.
    pub fn file(&self) -> Option<&Path> {
        self.file.as_deref()
    }

    /// Prints the problems of the document that was opened, and says whether one of them is an error. In a folder,
    /// each comes with its file and its line; nobody sees the files inside a `.dkw`, where it is placed by its block.
    pub fn print(&self, open: &OpenDocument, found: &[Diagnostic]) -> bool {
        match self.file {
            None => report::print_open(open, found),
            Some(_) => report::print(open.document(), found),
        }
    }

    /// Where the PDF of a document or presentation goes when the person gave no place:
    /// beside a file, with its name and `.pdf`; for a folder, `in_folder` (the usual place).
    pub fn pdf(&self, in_folder: PathBuf) -> PathBuf {
        self.file.as_ref().map_or(in_folder, |file| file.with_extension("pdf"))
    }

    /// The path the names of exports are made from: the folder itself, or, for a file, its
    /// own path without the ending (`/papers/Thèse` for `/papers/Thèse.dkw`). A new
    /// name is made by changing its last part (`Thèse-latex`, `Thèse.docx`).
    ///
    /// # Errors
    ///
    /// A message for the terminal when the folder cannot be named in full.
    pub fn like_folder(&self) -> Result<PathBuf, String> {
        match &self.file {
            Some(file) => Ok(file.with_extension("")),
            None => decker_session::existing_path(&self.folder)
                .map_err(|error| decker_disk::not_opened(&self.folder, &error)),
        }
    }

    /// The place of an export when the person gave none: beside the folder or the file, its
    /// name followed by `ending` (`-latex`, `.pptx`).
    ///
    /// # Errors
    ///
    /// As [`Named::like_folder`].
    pub fn beside(&self, ending: &str) -> Result<PathBuf, String> {
        // The full path, so that `decker export .` knows the name of the folder it is in.
        let full = self.like_folder()?;
        let name = full.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
        Ok(full.with_file_name(format!("{name}{ending}")))
    }

    /// The same for the chapter kept in `file` (`chapters/tank.md`), under its own name: beside its text,
    /// `chapters/tank-latex`, or beside the document when it's one file.
    ///
    /// # Errors
    ///
    /// As [`Named::like_folder`].
    pub fn beside_chapter(&self, file: &str, ending: &str) -> Result<PathBuf, String> {
        let name = Path::new(file).file_stem().unwrap_or_default().to_string_lossy().into_owned();
        Ok(self.like_folder()?.with_file_name(format!("{name}{ending}")))
    }
}

/// Opens a `.dkw`, `.dks` or `.dkl` file to change it, as an app does: it is locked, so that an app
/// that has it open does not lose what a command writes, nor the other way round.
///
/// # Errors
///
/// A message for the terminal: the file is open elsewhere, cannot be read, or has unsaved work of an
/// earlier run, which only the person can judge.
pub fn working(path: &Path) -> Result<Working, String> {
    let working = Working::open(&Area::standard(), path).map_err(|error| error.to_string())?;
    if working.has_earlier_work() {
        return Err(unsaved(path));
    }
    Ok(working)
}

/// What is said of a document with unsaved work, which a command leaves to the person.
pub fn unsaved(path: &Path) -> String {
    format!("{} has unsaved changes. Open it in decker, save or discard them, then try again.", path.display())
}

/// Changes a document or a presentation, a file or a folder: `work` is given its folder. A file is
/// saved after it; when anything fails it stays as it was, and nothing half done is kept for the
/// person to be asked about.
///
/// A folder that is open is not refused for that alone, as a file is. One with unsaved work kept on this computer, by an app that has it open or
/// by an earlier run, is refused; one that an app has open without such work changes under it, and
/// the app takes the change in, or asks when something was typed in the last seconds.
///
/// # Errors
///
/// The message of `work`, or one that says why the file cannot be opened or saved.
pub fn change<T>(path: &Path, work: impl FnOnce(&Path) -> Result<T, String>) -> Result<T, String> {
    let Home::File { path, .. } = Home::of(path) else {
        if decker_session::has_unsaved_work(path, &Area::standard()) {
            return Err(unsaved(path));
        }
        return work(path);
    };
    let mut working = working(&path)?;
    let done = work(working.folder()).and_then(|made| match working.save() {
        Ok(_) => Ok(made),
        Err(error) => Err(error.on_saving()),
    });
    if done.is_err() {
        // If even this fails, the next opening asks the person about the changes.
        let _ = working.reread();
    }
    working.finish();
    done
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_of_a_chapter_names_its_document_and_the_chapter() {
        let place = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(place.path().join("chapters")).unwrap();
        let main = "::: {.chapter file=\"chapters/tank.md\"}\n:::\n\n# Theory\n";
        std::fs::write(place.path().join("document.md"), main).unwrap();
        let tank = place.path().join("chapters/tank.md");
        std::fs::write(&tank, "+++\nmain = \"../document.md\"\n+++\n\n# Tank\n").unwrap();
        let (open, chapter) = Named::of(&tank).unwrap().open().unwrap();
        assert_eq!((open.document().chapters().len(), chapter.as_deref()), (2, Some("chapters/tank.md")));
        assert_eq!(Named::of(place.path()).unwrap().open().unwrap().1, None);
        let beside = Named::of(&tank).unwrap().beside_chapter("chapters/tank.md", "-word").unwrap();
        assert!(beside.ends_with("chapters/tank-word"), "{}", beside.display());
    }

    #[test]
    fn a_folder_and_a_file_are_read_the_same_way_with_names_beside_them() {
        let place = tempfile::tempdir().unwrap();
        let folder = place.path().join("paper");
        std::fs::create_dir(&folder).unwrap();
        std::fs::write(folder.join("document.md"), "Words.\n").unwrap();
        let file = place.path().join("Thèse n°2.dkw");
        decker_container::pack(&folder, &file, decker_container::Kind::Document).unwrap();

        let by_folder = Named::of(&folder).unwrap();
        assert_eq!(by_folder.folder(), folder);
        assert_eq!(by_folder.pdf(folder.join("document.pdf")), folder.join("document.pdf"));

        let by_file = Named::of(&file).unwrap();
        assert!(by_file.folder().join("document.md").is_file());
        // On Windows the full path of the system has a start of its own, which the program does not show.
        let full = decker_session::existing_path(place.path()).unwrap();
        assert_eq!(by_file.pdf(PathBuf::new()), full.join("Thèse n°2.pdf"));
        assert_eq!(by_file.like_folder().unwrap(), full.join("Thèse n°2"));
        let copy = by_file.folder().to_path_buf();
        drop(by_file);
        assert!(!copy.exists(), "the private copy is gone");
    }
}
